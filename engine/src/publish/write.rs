//! Writing to the folder. Its pages go first and its newest notice last, so somebody who reads it halfway sees the one before.
//!
//! What's about to be written is written down first, beside the key. So whatever a stopped publish left can be found again, and
//! nothing else in the folder is ever deleted.
use super::{
    State,
    choice::{Out, join},
    folder::{Before, Folder, NO_JEKYLL, place},
};
use crate::{R, action::Asked, answers::now, catalogue::limited, copy::room, disk, page, parts, shelf::Shelf};
use ferry_core::{
    Print, SecretKey,
    format::{Item, Latest, Library, Release},
    http::Thing,
    list::{self, List},
    name::clean,
    verdict::next_number,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// What's always left free on the disk.
const KEEP: u64 = 256 << 20;
/// What's being put where, kept beside the key until it's done. Each folder has its own, because you may go back to one later.
const DOING: &str = "publishing.json";
/// The prints of files that weren't there before, and the names they have while they're being written.
type Doing = (Vec<Print>, Vec<String>);

/// Every change to a disk asks first. A test can stop one here, and then it's as if Ferry was closed at that moment.
pub(super) fn step() -> R<()> {
    #[cfg(test)]
    super::tests::stop::step()?;
    Ok(())
}
pub(super) fn lock(dir: &File) -> io::Result<()> {
    #[cfg(test)]
    super::tests::stop::lock()?;
    dir.lock()
}

fn doing(home: &Path) -> BTreeMap<String, Doing> {
    serde_json::from_slice(&fs::read(home.join(DOING)).unwrap_or_default()).unwrap_or_default()
}
/// What we were putting in this folder the last time, if that was stopped.
pub(super) fn stopped(home: &Path, at: &Path) -> Doing {
    doing(home).remove(&at.display().to_string()).unwrap_or_default()
}
fn write_down(home: &Path, at: &Path, what: Option<Doing>) -> R<()> {
    let (mut all, at) = (doing(home), at.display().to_string());
    let had = match what {
        Some(what) => all.insert(at, what),
        None => all.remove(&at),
    };
    if all.is_empty() && had.is_none() {
        return Ok(());
    }
    step()?;
    if all.is_empty() {
        return Ok(fs::remove_file(home.join(DOING))?);
    }
    disk::secret(&home.join(DOING), &serde_json::to_vec(&all)?)
}
/// Writes it under another name first, so nobody ever sees half of one. Anybody may read these, so a host can serve them.
fn lay(part: &Path, what: &[u8], sure: bool) -> R<()> {
    step()?;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(part)?;
    // Handing it to the disk is quick. Waiting until the disk has it isn't, so that's done once for all the pages.
    let hand = |file: &File| match rustix::fs::fsync(file).map_err(io::Error::from) {
        Err(e) if !disk::unsupported(&e) => Err(e),
        _ => Ok(()),
    };
    let done = file.write_all(what).and_then(|()| if sure { disk::sync(&file) } else { hand(&file) });
    done.inspect_err(|_| drop(fs::remove_file(part)))?;
    step()
}
fn put(at: &Path, part: &str, what: &[u8], sure: bool) -> R<()> {
    let dir = at.parent().ok_or("That isn’t a place for a file")?;
    let part = dir.join(part);
    lay(&part, what, sure)?;
    fs::rename(&part, at).inspect_err(|_| drop(fs::remove_file(&part)))?;
    if sure { Ok(disk::sync(&File::open(dir)?)?) } else { Ok(()) }
}
/// A folder that can't be written to, said so somebody knows what to do about it.
pub(super) fn denied(e: Box<dyn Error + Send + Sync>) -> Box<dyn Error + Send + Sync> {
    use io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem};
    match e.downcast_ref::<io::Error>().map(io::Error::kind) {
        Some(PermissionDenied | ReadOnlyFilesystem) => {
            "Ferry isn’t allowed to write to that folder. Choose another one, or let Ferry write there".into()
        }
        _ => e,
    }
}

/// What a publish is about to sign, before any of it is written.
struct Signed {
    shelf: Print,
    number: u64,
    /// The list, and its parts if it has any.
    files: Vec<(Print, Vec<u8>)>,
    notice: Vec<u8>,
}
fn sign(state: &State, has: Option<&Before>, key: &SecretKey, name: &str, items: Vec<Item>) -> R<Signed> {
    let (by, was) = (key.public(), has.map_or(0, |has| has.latest.number));
    let number = next_number(state.number.max(was), now());
    let shelf = match has.and_then(|has| has.latest.shelf).or(state.shelf) {
        Some(id) => id,
        None => {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).map_err(|_| "Could not name this shelf")?;
            Print::from_bytes(bytes)
        }
    };
    let with_print = |raw: Vec<u8>| (Print::of(&raw), raw);
    let short = items.len() <= parts::SHORT;
    let mut files: Vec<_> = if short { vec![] } else { parts::cut(&items)?.into_iter().map(with_print).collect() };
    let parts = (!short).then(|| files.iter().map(|(print, _)| *print).collect());
    let items = if short { items } else { vec![] };
    // There are always links, even if there are none of them. That's how a reader knows this one has a profile.
    let about = Some(state.about.clone()).filter(|about| !about.is_empty());
    let links = Some(state.links.clone());
    let raw = list::seal(&Library { by, name: name.into(), number, items, parts, about, links }, key)?;
    let list = Print::of(&raw);
    files.push((list, raw));
    Ok(Signed { shelf, number, files, notice: list::seal(&Latest { shelf: Some(shelf), by, number, list }, key)? })
}

impl Folder {
    /// A file that has to be there: it's there already, or it's still on your shelf.
    fn file(&self, part: &str, print: Print, bytes: u64, get: impl FnOnce() -> Option<Vec<u8>>) -> R<bool> {
        let at = place(&self.at, Thing::File(print));
        // It may have gone bad since, or been cut short, and then nobody could read it.
        let plain = fs::symlink_metadata(&at).is_ok_and(|m| m.is_file() && m.len() == bytes);
        if plain && limited(&at, bytes).is_ok_and(|raw| Print::of(&raw) == print) {
            return Ok(true);
        }
        let Some(raw) = get().filter(|raw| Print::of(raw) == print) else { return Ok(false) };
        put(&at, part, &raw, false)?;
        Ok(true)
    }
    /// Adds these to what's listed there, and signs the list again. Says how many are new, and how many there are.
    pub(super) fn add(
        &mut self,
        a: &Asked,
        shelf: &Shelf,
        state: &mut State,
        key: &SecretKey,
        name: &str,
        new: Vec<Out>,
    ) -> R<(usize, usize)> {
        let had: Vec<Print> = self.listed.iter().map(|out| out.item.release).collect();
        let mut all = self.listed.clone();
        for out in new {
            join(&mut all, out);
        }
        if self.make {
            step()?;
            fs::create_dir(&self.at)?;
            self.hold();
            self.make = false;
        }
        // Everything that will be listed has to be there, and be right, before the list says so.
        let mut releases = HashMap::new();
        let (mut need, mut missing) = (0u64, vec![]);
        for out in &all {
            let (raw, release) = self.release(shelf, &out.item)?.ok_or_else(|| self.lost(&out.item))?;
            need = need.saturating_add(raw.len() as u64);
            for file in &release.files {
                let at = place(&self.at, Thing::File(file.print));
                let here = fs::symlink_metadata(at).is_ok_and(|m| m.len() == file.bytes);
                need = need.saturating_add(if here { 0 } else { file.bytes });
            }
            releases.insert(out.item.release, (raw, release));
        }
        room(&self.at, need, KEEP)?;
        let signed = sign(state, self.has.as_ref(), key, name, all.iter().map(|out| out.item.clone()).collect())?;
        let pages = releases.iter().flat_map(|(id, (_, release))| release.files.iter().map(|f| f.print).chain([*id]));
        let part = self.begin(a.home, shelf, &pages.chain(signed.files.iter().map(|(print, _)| *print)).collect())?;
        for dir in ["f", "by"] {
            fs::create_dir_all(self.at.join(dir))?;
        }
        for out in &all {
            let Some((raw, release)) = releases.get(&out.item.release) else { continue };
            if !had.contains(&out.item.release) {
                (a.say)(&format!("  {}", clean(&release.title)));
            }
            for file in &release.files {
                if !self.file(&part, file.print, file.bytes, || page::local(shelf, &file.print))? {
                    missing.push(clean(&release.title));
                    break;
                }
            }
            self.file(&part, out.item.release, raw.len() as u64, || Some(raw.clone()))?;
        }
        if let Some(first) = missing.first() {
            return Err(format!("Some pages of {first} aren’t on this device or in that folder. Choose the folder you published to before").into());
        }
        for (print, raw) in &signed.files {
            put(&place(&self.at, Thing::File(*print)), &part, raw, true)?;
        }
        self.page(&part, name)?;
        // Everything is on the disk before anything says it's there.
        disk::sync(&File::open(self.at.join("f"))?)?;
        let (by, notice) = (self.at.join("by"), place(&self.at, Thing::Newest(key.public())));
        lay(&by.join(&part), &signed.notice, true)?;
        self.still(key, self.has.as_ref().map(|has| &has.raw))?;
        fs::rename(by.join(&part), notice)?;
        disk::sync(&File::open(by)?)?;
        self.still(key, Some(&signed.notice))?;
        write_down(a.home, &self.at, None)?;
        let added = all.iter().filter(|out| !had.contains(&out.item.release)).count();
        (state.shelf, state.number, state.all) = (Some(signed.shelf), signed.number, all);
        Ok((added, state.all.len()))
    }
    /// Whether the notice is still the one we know. A folder that's on a network or synced can't always be held.
    fn still(&self, key: &SecretKey, notice: Option<&Vec<u8>>) -> R<()> {
        let at = place(&self.at, Thing::Newest(key.public()));
        let now = if at.try_exists()? { Some(limited(&at, Latest::MOST)?) } else { None };
        if now.as_ref() == notice {
            return Ok(());
        }
        Err("Another device published to this folder at the same time. Look again, and publish again".into())
    }
    /// Clears what a publish that was stopped left here and this one doesn't want, such as a chapter you've now left out. Then
    /// it writes down what it's about to put here, and under what name while it's being written.
    fn begin(&self, home: &Path, shelf: &Shelf, want: &HashSet<Print>) -> R<String> {
        let (mut ours, parts) = stopped(home, &self.at);
        for at in parts.iter().flat_map(|part| ["", "f", "by"].map(|dir| self.at.join(dir).join(part))) {
            if fs::symlink_metadata(&at).is_ok() {
                step()?;
                fs::remove_file(at)?;
            }
        }
        // It may have been stopped just after its notice went out. Then all that is public, and nothing of it is cleared.
        if !ours.is_empty() {
            let listed = self.standing(shelf)?;
            ours.retain(|print| !listed.contains(print));
        }
        for print in ours.extract_if(.., |print| !want.contains(print)) {
            let at = place(&self.at, Thing::File(print));
            if fs::read(&at).is_ok_and(|raw| Print::of(&raw) == print) {
                step()?;
                fs::remove_file(at)?;
            }
        }
        let fresh = |print: &&Print| fs::symlink_metadata(place(&self.at, Thing::File(**print))).is_err();
        ours.extend(want.iter().filter(fresh));
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|_| "Could not name a file")?;
        let part = format!(".ferry-{}.part", u64::from_le_bytes(bytes));
        write_down(home, &self.at, Some((ours, vec![part.clone()])))?;
        Ok(part)
    }
    /// Every file that somebody who reads the folder now could ask for.
    fn standing(&self, shelf: &Shelf) -> R<HashSet<Print>> {
        let Some(has) = &self.has else { return Ok(HashSet::new()) };
        let mut all: HashSet<Print> = has.library.parts.iter().flatten().copied().chain([has.latest.list]).collect();
        for out in &self.listed {
            let release: Option<(_, Release)> = self.release(shelf, &out.item)?;
            all.extend(release.iter().flat_map(|(_, release)| &release.files).map(|file| file.print));
            all.insert(out.item.release);
        }
        Ok(all)
    }
    /// For somebody who opens the link in a browser. One you wrote or changed yourself stays as it is.
    fn page(&self, part: &str, name: &str) -> R<()> {
        let (at, all) = (self.at.join("index.html"), self.at.join(NO_JEKYLL));
        if !all.try_exists()? {
            put(&all, part, b"", false)?;
        }
        if fs::symlink_metadata(&at).is_ok() && !fs::read_to_string(&at).is_ok_and(|text| ours(&text)) {
            return Ok(());
        }
        put(&at, part, browser(&safe(name)).as_bytes(), false)
    }
}
fn safe(name: &str) -> String {
    name.chars().map(|c| if "<>&\"'".contains(c) { format!("&#{};", c as u32) } else { c.into() }).collect()
}
fn browser(name: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\n<title>{name}</title>\n<style>body{{font:18px/1.5 system-ui;max-width:32rem;margin:15vh auto;padding:0 24px;color-scheme:light dark}}</style>\n<h1>{name}</h1>\n<p>These are comics for Ferry. To read them, copy the whole link you were sent, with everything after the #, and add it in Ferry.\n"
    )
}
/// Whether this is the page Ferry makes, word for word, whatever name you had then.
pub(super) fn ours(text: &str) -> bool {
    let name = text.split_once("<title>").and_then(|(_, rest)| rest.split_once("</title>"));
    name.is_some_and(|(name, _)| browser(name) == text)
}
