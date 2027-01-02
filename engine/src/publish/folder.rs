//! The folder itself. Its pages go first and its newest notice last, so somebody who reads it halfway sees the one before.
use super::{Out, State, profile::shown};
use crate::{R, action::Asked, answers::now, catalogue::limited, copy::room, disk, page, parts, shelf::Shelf, theirs};
use ferry_core::{
    Print, SecretKey,
    format::{Item, Latest, Library, Release},
    http::Thing,
    list::{self, List},
    name::clean,
    verdict::next_number,
};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

/// What's always left free on the disk.
const KEEP: u64 = 256 << 20;
/// Our page for a browser says this, so Ferry never writes over a page of yours.
const OURS: &str = "<!-- made by Ferry -->";

/// What was listed there last, and who it said you are.
type Before = (Latest, Library, Vec<Item>);

pub(super) struct Folder {
    pub(super) at: PathBuf,
    /// What's there already, if it's yours.
    has: Option<Before>,
}

/// Where a file goes, by the address a reader asks for.
fn place(at: &Path, thing: Thing) -> PathBuf {
    at.join(thing.path().trim_start_matches('/'))
}
fn empty(at: &Path) -> R<bool> {
    Ok(!fs::read_dir(at)?.flatten().any(|e| e.file_name() != ".DS_Store"))
}
/// What you published there before. A folder that says it's yours and can't prove it is never written to.
fn before(at: &Path, key: &SecretKey) -> R<Option<Before>> {
    let notice = place(at, Thing::Newest(key.public()));
    if !notice.try_exists()? {
        return Ok(None);
    }
    let odd = |_| format!("What was published in {} is damaged. Choose another folder", at.display());
    let (lock, latest): (u8, Latest) = list::open_with(&limited(&notice, Latest::MOST)?, key.public()).map_err(odd)?;
    if lock > key.lock() {
        return Err("That folder was signed with a newer key of yours. Restore your newest spare code first".into());
    }
    let get = |print: Print, most| {
        let raw = limited(&place(at, Thing::File(print)), most)?;
        if Print::of(&raw) == print { Ok(raw) } else { Err(ferry_core::Fault::Changed.into()) }
    };
    let odd = |e| format!("What was published in {} can’t be read ({e}). Choose another folder", at.display());
    let library: Library = list::open(&get(latest.list, Library::MOST).map_err(odd)?, key.public())?;
    let (_, items) = theirs::whole(key.public(), latest.list, get).map_err(odd)?;
    Ok(Some((latest, library, items)))
}
/// The folder to use: the one you chose if it's yours already or has nothing in it, and a new one inside it if not.
/// `last` is the one from before. It's still the one if you choose what it's in, even if you have a new name now.
pub(super) fn find(a: &Asked, shelf: &Shelf, to: &Path, last: &Path, key: &SecretKey, name: &str) -> R<Folder> {
    let mut to = to.canonicalize().map_err(|_| format!("There’s no folder at {}", to.display()))?;
    if last.parent() == Some(&to) && place(last, Thing::Newest(key.public())).exists() {
        to = last.to_path_buf();
    }
    let home = a.home.canonicalize()?;
    if [&shelf.root, &home].iter().any(|private| to.starts_with(private)) {
        return Err("Choose a folder outside your library. Everything in this one will be public".into());
    }
    if let Some(has) = before(&to, key)? {
        return Ok(Folder { at: to, has: Some(has) });
    }
    if empty(&to)? {
        return Ok(Folder { at: to, has: None });
    }
    for n in 1..100 {
        let at = to.join(if n == 1 { clean(name) } else { format!("{} {n}", clean(name)) });
        if !at.try_exists()? {
            fs::create_dir(&at)?;
        } else if !at.is_dir() || shelf.root.starts_with(&at) || home.starts_with(&at) {
            continue;
        }
        let has = before(&at, key)?;
        if has.is_some() || empty(&at)? {
            return Ok(Folder { at, has });
        }
    }
    Err("Choose an empty folder".into())
}
/// Anybody may read these, so a host can serve them. Nobody ever sees half of one.
fn put(at: &Path, what: &[u8], sure: bool) -> R<()> {
    let dir = at.parent().ok_or("That isn’t a place for a file")?;
    let part = dir.join(format!(".ferry-{}.part", std::process::id()));
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(&part)?;
    let done = file.write_all(what).and_then(|()| if sure { disk::sync(&file) } else { Ok(()) });
    done.and_then(|()| fs::rename(&part, at)).inspect_err(|_| drop(fs::remove_file(&part)))?;
    if sure { Ok(disk::sync(&fs::File::open(dir)?)?) } else { Ok(()) }
}

impl Folder {
    /// A file that has to be there: it's there already, or it's still on your shelf.
    fn file(&self, print: Print, bytes: u64, get: impl FnOnce() -> Option<Vec<u8>>) -> R<bool> {
        let at = place(&self.at, Thing::File(print));
        if fs::symlink_metadata(&at).is_ok_and(|m| m.is_file() && m.len() == bytes) {
            return Ok(true);
        }
        let Some(raw) = get().filter(|raw| Print::of(raw) == print) else { return Ok(false) };
        put(&at, &raw, false)?;
        Ok(true)
    }
    fn release(&self, shelf: &Shelf, item: &Item) -> R<Option<(Vec<u8>, Release)>> {
        let there = limited(&place(&self.at, Thing::File(item.release)), Release::MOST);
        let right = |raw: &Vec<u8>| Print::of(raw) == item.release;
        let raw = match there.ok().filter(right) {
            Some(raw) => Some(raw),
            None => shelf.release(&item.release)?.filter(right),
        };
        Ok(raw.map(|raw| list::open(&raw, item.from).map(|release| (raw, release))).transpose()?)
    }
    /// Adds these to what was published before, and signs the list again. Says how many are new, and how many there are.
    pub(super) fn add(
        &mut self,
        a: &Asked,
        shelf: &Shelf,
        state: &mut State,
        key: &SecretKey,
        name: &str,
        new: Vec<(Out, Release)>,
    ) -> R<(usize, usize)> {
        // The folder may have been used from another device, or after you got your key back. Whichever is later counts.
        let later = self.has.take().filter(|(latest, ..)| latest.number >= state.number || latest.shelf != state.shelf);
        if let Some((latest, library, items)) = later {
            // With your key back on a new computer, the folder still knows what you said about yourself.
            if state.shelf.is_none() && state.about.is_empty() && state.links.is_empty() {
                (state.about, state.links) =
                    shown(library.about.as_deref(), library.links.as_deref().unwrap_or_default());
            }
            let mut all = vec![];
            for item in items {
                let (_, release) = self.release(shelf, &item)?.ok_or_else(|| self.lost(&item))?;
                all.push(Out::new(item, &release));
            }
            (state.shelf, state.number, state.all) = (latest.shelf, state.number.max(latest.number), all);
        }
        let id = match state.shelf {
            Some(id) => id,
            None => {
                let mut bytes = [0; 32];
                getrandom::fill(&mut bytes).map_err(|_| "Could not name this shelf")?;
                Print::from_bytes(bytes)
            }
        };
        let had: Vec<Print> = state.all.iter().map(|out| out.item.release).collect();
        for (out, _) in new {
            join(&mut state.all, out);
        }
        // Everything that will be listed has to be there, and be right, before the list says so.
        let mut releases = HashMap::new();
        let (mut need, mut missing) = (0u64, vec![]);
        for out in &state.all {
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
        for dir in ["f", "by"] {
            fs::create_dir_all(self.at.join(dir))?;
        }
        for out in &state.all {
            let Some((raw, release)) = releases.get(&out.item.release) else { continue };
            if !had.contains(&out.item.release) {
                (a.say)(&format!("  {}", clean(&release.title)));
            }
            for file in &release.files {
                if !self.file(file.print, file.bytes, || page::local(shelf, &file.print))? {
                    missing.push(clean(&release.title));
                    break;
                }
            }
            self.file(out.item.release, raw.len() as u64, || Some(raw.clone()))?;
        }
        if let Some(first) = missing.first() {
            return Err(format!("Some pages of {first} aren’t on this device or in that folder. Choose the folder you published to before").into());
        }
        let items: Vec<Item> = state.all.iter().map(|out| out.item.clone()).collect();
        self.sign(state, id, key, name, items)?;
        let added = state.all.iter().filter(|out| !had.contains(&out.item.release)).count();
        Ok((added, state.all.len()))
    }
    fn lost(&self, item: &Item) -> String {
        let title = clean(item.title.as_deref().unwrap_or("a chapter"));
        format!("{title} isn’t on this device or in that folder any more. Choose the folder you published to before")
    }
    /// Signs what's listed there again, with your name and profile as they are now.
    fn sign(&self, state: &mut State, id: Print, key: &SecretKey, name: &str, items: Vec<Item>) -> R<()> {
        let (by, number) = (key.public(), next_number(state.number, now()));
        let (items, parts) = if items.len() <= parts::SHORT {
            (items, None)
        } else {
            let mut all = vec![];
            for raw in parts::cut(&items)? {
                all.push(Print::of(&raw));
                put(&place(&self.at, Thing::File(Print::of(&raw))), &raw, true)?;
            }
            (vec![], Some(all))
        };
        // There are always links, even if there are none of them. That's how a reader knows this one has a profile.
        let about = Some(state.about.clone()).filter(|about| !about.is_empty());
        let links = Some(state.links.clone());
        let raw = list::seal(&Library { by, name: name.into(), number, items, parts, about, links }, key)?;
        let now = Latest { shelf: Some(id), by, number, list: Print::of(&raw) };
        put(&place(&self.at, Thing::File(now.list)), &raw, true)?;
        self.page(name)?;
        put(&place(&self.at, Thing::Newest(by)), &list::seal(&now, key)?, true)?;
        (state.shelf, state.number) = (Some(id), number);
        Ok(())
    }
    /// For somebody who opens the link in a browser.
    fn page(&self, name: &str) -> R<()> {
        let at = self.at.join("index.html");
        let ours = |text: String| text.contains(OURS);
        if at.try_exists()? && !fs::read_to_string(&at).is_ok_and(ours) {
            return Ok(());
        }
        let safe: String =
            name.chars().map(|c| if "<>&\"'".contains(c) { format!("&#{};", c as u32) } else { c.into() }).collect();
        let page = format!(
            "<!doctype html>\n{OURS}\n<html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\n<title>{safe}</title>\n<style>body{{font:18px/1.5 system-ui;max-width:32rem;margin:15vh auto;padding:0 24px;color-scheme:light dark}}</style>\n<h1>{safe}</h1>\n<p>These are comics for Ferry. To read them, copy the whole link you were sent, with everything after the #, and add it in Ferry.\n"
        );
        put(&at, page.as_bytes(), false)
    }
}
/// Puts a chapter where the one it replaces was, or after the last of its series.
fn join(all: &mut Vec<Out>, out: Out) {
    if all.iter().any(|old| old.line == out.line && old.number > out.number) {
        return;
    }
    let spot = all.iter().position(|old| old.is(&out));
    // All of a series goes by the title it has now.
    let was = spot.and_then(|n| all.get(n)).and_then(|old| old.item.series.clone());
    if was.is_some() && was != out.item.series {
        for old in all.iter_mut().filter(|old| old.item.series == was) {
            old.item.series.clone_from(&out.item.series);
        }
    }
    all.retain(|old| !old.is(&out));
    let after = || all.iter().rposition(|old| old.item.series == out.item.series).map(|n| n + 1);
    let spot = spot.or_else(after).unwrap_or(all.len()).min(all.len());
    all.insert(spot, out);
}
/// Signs the folder again after your name or profile changed.
pub(super) fn again(a: &Asked, shelf: &Shelf, state: &mut State, key: &SecretKey, name: &str) -> R<()> {
    let at = PathBuf::from(&state.to);
    let has = before(&at, key)?.ok_or("The folder you published to isn’t there any more")?;
    Folder { at, has: Some(has) }.add(a, shelf, state, key, name, vec![]).map(drop)
}
