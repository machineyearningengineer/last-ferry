//! Your whole shelf in one file, to move it somewhere else: the comics, what you've read and marked, and how you like it.
//!
//! Your key stays behind, because whoever has it can be you. So do the links to your other devices. Unpacking only adds:
//! it never changes a file that's there, and a pack from a stranger can't do anything but add comics and places in them.
use crate::{
    R, about,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{hex, keep_free, many},
    coming,
    copy::room,
    disk, dress, scan,
    shelf::{Shelf, Stamp, liked, piles},
    size, view,
};
use aws_lc_rs::digest;
use ferry_core::Print;
use serde_json::{Value, json};
#[cfg(test)]
use std::fs::{self, OpenOptions};
use std::{
    cell::Cell,
    fs::File,
    io::Write,
    os::unix::fs::FileExt,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};
mod readback;
mod small;
mod staging;
mod unpack;
mod zip;

const TO: Need =
    Need { name: "to", kind: Kind::Text, must: true, says: "A new file, such as shelf.ferry, outside the folder" };
const FROM: Need = Need { name: "from", kind: Kind::Text, must: true, says: "The file `ferry pack` made" };
pub(crate) const PACK: Action = Action {
    name: "pack",
    says: "Put your whole shelf in one file, to move it somewhere else: the comics, what you've read and marked, and your theme. Your key isn't in it",
    needs: &[
        TO,
        may(
            "small",
            Kind::Yes,
            "Make JPEG pages about a fifth smaller, in a CBZ, CBT or PDF too. They come back exactly as they were, but only Ferry can unpack them",
        ),
        KEEP_FREE,
    ],
    does: Does::Changes,
    run: pack,
};
pub(crate) const UNPACK: Action = Action {
    name: "unpack",
    says: "Add everything in a pack to this folder. It only adds: nothing that's here is changed",
    needs: &[FROM, KEEP_FREE],
    does: Does::Changes,
    run: unpack::unpack,
};
const KEEP_FREE: Need = may("keep-free", Kind::Number, "Gigabytes of disk to leave alone. 2 unless you say otherwise");

/// How this file is laid out. A later Ferry may need another.
const LAYOUT: u64 = 1;
/// The last thing in it: every file's fingerprint, and what's yours.
const ABOUT: &str = "ferry.json";
const NEWER: &str = "A newer Ferry made this pack. `ferry update` first";
/// Files as they are, and files in pieces.
const PLAIN: &str = "comics/";
const SMALL: &str = "small/";
/// How each file is stored. When something better than Lepton comes along it gets another name, and old packs still open.
const LEPTON: &str = "lepton";
const AS_IT_WAS: &str = "";
/// What you did with a comic. Everything else we know is about your devices, or is something you removed.
const YOURS: [&str; 9] = ["place", "when", "done", "mark", "star", "jot", "jotted", "kept-in", "private"];
/// Your piles go too, and what you said about a whole series.
fn goes(what: &str) -> bool {
    YOURS.contains(&what) || what == view::WHAT || liked::WHAT.contains(&what) || piles::WHAT.contains(&what)
}
/// What you chose for the shelf that means the same anywhere.
const CHOSE: [&str; 3] = ["name", "limit", "paused"];

/// Says how far it is, but not too often.
struct Progress<'a> {
    say: &'a dyn Fn(&str),
    all: usize,
    last: Cell<Instant>,
}
impl Progress<'_> {
    fn at(&self, what: &str, n: usize) {
        if self.last.get().elapsed() > Duration::from_secs(2) {
            self.last.set(Instant::now());
            (self.say)(&format!("{what} {n} of {}", self.all));
        }
    }
}
fn progress<'a>(a: &'a Asked, all: usize) -> Progress<'a> {
    Progress { say: a.say, all, last: Cell::new(Instant::now()) }
}
fn print(sum: digest::Context) -> R<Print> {
    Ok(Print::from_bytes(sum.finish().as_ref().try_into()?))
}

/// One file in a pack.
struct Packed {
    path: String,
    print: Print,
    bytes: u64,
    small: bool,
    /// Where it is in the pack. Only known when reading one.
    start: u64,
    size: u64,
}
impl Packed {
    fn name(&self) -> String {
        format!("{}{}", if self.small { SMALL } else { PLAIN }, self.path)
    }
    /// Reads it out of the pack, a little at a time, and says whether it's what was packed.
    fn out(&self, pack: &File, to: &mut dyn FnMut(&[u8]) -> R<()>) -> R<()> {
        let (mut sum, mut bytes) = (digest::Context::new(&digest::SHA256), 0);
        let mut take = |b: &[u8]| {
            bytes += b.len() as u64;
            // A page that claims to be small and isn't stops here, not when the disk is full.
            if bytes > self.bytes {
                return Err("it's bigger than it says".into());
            }
            sum.update(b);
            to(b)
        };
        if self.small {
            small::grow(pack, self.start, self.size, &mut take)?;
        } else {
            let end = self.start + self.size;
            for at in (self.start..end).step_by(small::STEP as usize) {
                take(&zip::read(pack, at, small::STEP.min(end - at)).ok_or("the pack can't be read")?)?;
            }
        }
        if print(sum)? == self.print { Ok(()) } else { Err("it's damaged inside the pack".into()) }
    }
}

fn pack(a: &Asked) -> R<Answer> {
    let (shelf, to) = (a.shelf()?, Path::new(a.text("to").unwrap_or("")));
    let name = to.file_name().ok_or("Say what to call the new file, like shelf.ferry")?;
    let dir = to.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let dir = dir.canonicalize().map_err(|_| format!("I can't find {}", dir.display()))?;
    let to = dir.join(name);
    if to.exists() {
        return Err(format!("{} is already there. Choose another name", to.display()).into());
    }
    if dir.starts_with(&shelf.root) {
        return Err("A pack can't go inside the folder it's made from. Put it somewhere else".into());
    }
    let (mut files, later, other) = scan::walk(&shelf.root)?;
    files.extend(later);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut stage = staging::Stage::new(&dir)?;
    let Made { packed, facts, marks, remembered, long, trouble } = write(a, &shelf, &files, &dir, &stage.file)?;
    stage.publish(&to)?;
    let (bytes, away) = (packed.iter().map(|p| p.bytes).sum::<u64>(), coming::lists(&shelf.root).len());
    let mut text = format!(
        "Packed {} into {}, {}{}{}\nEvery byte was read back and matches. It says what you've read, so keep it to yourself. \
         Your key isn't in it. `ferry spare` moves that",
        many(packed.len() as u64, "file"),
        to.display(),
        size(long),
        if long < bytes { format!(", down from {}", size(bytes)) } else { String::new() },
        if marks > 0 { format!(", and where you are in {}", many(marks, "chapter")) } else { String::new() },
    );
    if remembered > 0 {
        text += &format!("\nRemembered works outside this pack: {remembered}. Use `ferry export` to take them too");
    }
    if away > 0 {
        let are = if away == 1 { " is" } else { " are" };
        text += &format!("\n{} only listed on this device, so not in the pack", many(away as u64, "chapter") + are);
    }
    if !other.is_empty() {
        let shown = |at: &PathBuf| at.strip_prefix(&shelf.root).unwrap_or(at).display().to_string();
        let some = other.iter().take(5).map(shown).collect::<Vec<_>>().join(", ");
        let more = if other.len() > 5 { format!(" and {} more", other.len() - 5) } else { String::new() };
        text += &format!("\nNot in it, because Ferry can't read them: {some}{more}. Move those yourself");
    }
    let data = json!({ "to": to, "files": packed.len(), "bytes": bytes, "packed": long, "facts": facts, "away": away, "other": other.len(),
        "rememberedOutsidePack": remembered, "trouble": trouble });
    Ok(tell(data, text, &trouble))
}
/// What went in.
struct Made {
    packed: Vec<Packed>,
    facts: usize,
    marks: u64,
    remembered: usize,
    long: u64,
    trouble: Vec<String>,
}
/// Count both copies of each ZIP name, the index and the uncompressed file bytes.
/// Use the same snapshot of the reader's settings and progress as the writer.
fn space(root: &Path, files: &[(PathBuf, Stamp)], about: &Value) -> R<u64> {
    let mut total = zip::overhead(ABOUT.len()).saturating_add(about.to_string().len() as u64);
    let print = Print::of(&[]).to_string();
    for (at, stamp) in files {
        let inside = at.strip_prefix(root)?.to_string_lossy();
        let bytes = stamp.size as u64;
        let row = json!([inside, print, bytes, LEPTON]);
        total = total
            .saturating_add(bytes)
            .saturating_add(zip::record(PLAIN.len() + inside.len()))
            .saturating_add(row.to_string().len() as u64 + 1);
    }
    Ok(total)
}
fn write(a: &Asked, shelf: &Shelf, files: &[(PathBuf, Stamp)], dir: &Path, out: &File) -> R<Made> {
    let mut facts = shelf.facts()?;
    let remembered = crate::shelf::entries_in(&facts).iter().filter(|e| !e.off).count();
    let elsewhere = shelf.only_elsewhere()?;
    facts.retain(|f| goes(&f.what) && !(f.what == "private" && elsewhere.contains(&f.spot)));
    let marks = facts.iter().filter(|f| f.what == "place" && !f.value.is_empty()).count() as u64;
    let mut about = json!({
        "ferry": LAYOUT,
        "files": [],
        "yours": facts.iter().map(|f| json!([hex(&f.about), f.what, f.spot, f.value, f.at])).collect::<Vec<_>>(),
        "chose": CHOSE.iter().map(|c| Ok(json!([c, shelf.own(c)?]))).collect::<R<Vec<_>>>()?,
        "look": dress::kept(a.home),
    });

    room(dir, space(&shelf.root, files, &about)?, keep_free(a))?;
    let began = Instant::now();
    let (mut zip, mut packed, mut trouble) = (zip::Zip::new(out)?, vec![], vec![]);
    let show = progress(a, files.len());
    for (n, (at, stamp)) in files.iter().enumerate() {
        show.at("Packing", n + 1);
        let inside = at.strip_prefix(&shelf.root)?;
        match one(&mut zip, at, inside, stamp, a.yes("small")) {
            Ok(done) => packed.push(done),
            // A full disk stops it. One bad file doesn't.
            Err(e) if disk::free(dir)? < 1 << 20 => return Err(e),
            Err(e) => trouble.push(format!("{}: {e}", inside.display())),
        }
    }
    about["files"] = Value::Array(
        packed
            .iter()
            .map(|p| json!([p.path, p.print.to_string(), p.bytes, if p.small { LEPTON } else { AS_IT_WAS }]))
            .collect::<Vec<_>>(),
    );
    let about = about.to_string();
    if about.len() as u64 > zip::MOST {
        return Err("There are too many files for one pack. Pack a folder inside it".into());
    }
    zip.put(ABOUT, about.len() as u64, |pen| Ok(pen.write_all(about.as_bytes())?))?;
    let long = zip.finish()?;
    out.sync_all()?;
    let elapsed = began.elapsed();
    // You may be about to wipe this computer. So it's opened the way another one will, from the disk itself.
    disk::past_the_cache(out);
    let (packed, _) = open(out)?;
    let show = progress(a, packed.len());
    let hands = readback::hands(out, &packed, a.yes("small"), long, elapsed);
    readback::check(out, &packed, hands, |n| show.at("Checking", n))?;
    Ok(Made { packed, facts: facts.len(), marks, remembered, long, trouble })
}
fn one(zip: &mut zip::Zip, at: &Path, inside: &Path, stamp: &Stamp, small: bool) -> R<Packed> {
    let path =
        inside.to_str().filter(|p| safe(p).is_some()).ok_or("another computer couldn't have a file with this name")?;
    let (file, long) = (File::open(at)?, stamp.size as u64);
    let from = disk::Bytes(&file, long);
    let small = small && !about::beside(at);
    let mut sum = digest::Context::new(&digest::SHA256);
    let mut packed = Packed { path: path.into(), print: Print::of(&[]), bytes: long, small, start: 0, size: 0 };
    zip.put(&packed.name(), long, |pen| {
        if small {
            small::shrink(&from, pen, |b| sum.update(b))?;
        } else {
            for start in (0..long).step_by(small::STEP as usize) {
                let mut b = vec![0; small::STEP.min(long - start) as usize];
                file.read_exact_at(&mut b, start)?;
                sum.update(&b);
                pen.write_all(&b)?;
            }
        }
        if Stamp::of(&file.metadata()?) == *stamp { Ok(()) } else { Err("it's being changed".into()) }
    })?;
    packed.print = print(sum)?;
    Ok(packed)
}

/// Where a file goes, if its name stays inside the folder and it's something Ferry reads.
fn safe(path: &str) -> Option<&Path> {
    let at = Path::new(path);
    let plain = |c: Component| matches!(c, Component::Normal(n) if !n.as_encoded_bytes().starts_with(b"."));
    let odd = |c: char| c.is_control() || c == '\\';
    (at.components().all(plain) && !path.contains(odd) && path.len() < 4096 && scan::ours(at)).then_some(at)
}
/// What's in a pack, once all of it makes sense. Nobody has checked the files yet.
fn open(pack: &File) -> R<(Vec<Packed>, Value)> {
    if !zip::is_pack(pack) {
        return Err("That isn't something `ferry pack` made".into());
    }
    let cut = "The pack is damaged, or only part of it was copied";
    let inside = zip::list(pack).ok_or(cut)?;
    let last = inside.last().filter(|e| e.name == ABOUT && e.size <= zip::MOST).ok_or(cut)?;
    let about: Value = serde_json::from_slice(&zip::read(pack, last.start, last.size).ok_or(cut)?).map_err(|_| cut)?;
    if about["ferry"] != LAYOUT {
        return Err(NEWER.into());
    }
    let files = about["files"].as_array().ok_or(cut)?;
    // The first test version only said yes or no.
    let how = |v: &Value| {
        v.as_bool().or(v.as_str().and_then(|how| [AS_IT_WAS, LEPTON].iter().position(|k| *k == how)).map(|n| n == 1))
    };
    if files.iter().any(|v| how(&v[3]).is_none()) {
        return Err(NEWER.into());
    }
    // The first entry says what it is, and the last is the list.
    if files.len() + 2 != inside.len() {
        return Err(cut.into());
    }
    let read = |(v, e): (&Value, &zip::Entry)| {
        let (path, small) = (v[0].as_str()?.to_string(), how(&v[3])?);
        let (print, bytes) = (Print::read(v[1].as_str()?)?, v[2].as_u64()?);
        let p = Packed { path, print, bytes, small, start: e.start, size: e.size };
        (p.name() == e.name && (small || bytes == e.size)).then_some(p)
    };
    let files = files.iter().zip(inside.iter().skip(1)).map(read).collect::<Option<_>>().ok_or(cut)?;
    Ok((files, about))
}

fn tell(data: Value, mut text: String, trouble: &[String]) -> Answer {
    for t in trouble.iter().take(20) {
        text += &format!("\n  Left out {t}");
    }
    if trouble.len() > 20 {
        text += &format!("\n  And {} more", trouble.len() - 20);
    }
    Answer { well: trouble.is_empty(), ..Answer::new(data, text) }
}

#[cfg(test)]
mod tests;
