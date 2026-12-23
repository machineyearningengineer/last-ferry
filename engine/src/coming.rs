//! Copies that aren't finished. Each has a hidden folder with its signed list, and every page that arrives waits beside
//! them under its own fingerprint. What's here is always counted from those files, so nothing can remember it wrongly,
//! and pulling the plug loses nothing.
//!
//! Pausing is only a file called `held`. It's your choice on your own disk, so no other ferry is told.
use crate::{
    R,
    answers::hex,
    line::{Fill, Stop},
    page::Piece,
    shelf::Shelf,
};
use ferry_core::{Have, Picture, Print, PublicKey, format::Release, list};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Hidden, so nothing that reads the folder sees half a chapter.
const PLACE: &str = ".ferry-coming";
const HELD: &str = "held";
const READING: &str = "reading";
/// Why it isn't moving, until somebody tries again.
const STUCK: &str = "stuck";

fn place(root: &Path) -> PathBuf {
    root.join(PLACE)
}
/// Where a page waits until its chapter is whole.
fn waits(root: &Path, print: &Print) -> PathBuf {
    place(root).join("pages").join(print.to_string())
}
/// Gone already is as good as removed.
fn gone(done: std::io::Result<()>) -> R<()> {
    done.or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e.into()) })
}

/// What we need to know before opening the list.
pub(crate) struct Note {
    pub(crate) release: Print,
    /// Who signed it.
    pub(crate) by: PublicKey,
    /// The link it's coming from.
    pub(crate) from: String,
    pub(crate) title: String,
    pub(crate) series: Option<String>,
    /// Which came first.
    pub(crate) turn: u64,
}
impl Note {
    /// Where its series is on the shelf, or will be.
    fn series_at(&self) -> Option<Vec<u8>> {
        self.series.as_ref().map(|s| format!("{s}/").into_bytes())
    }
    /// Chapters of one series are shown, paused and carried on together. It's the same id the shelf uses.
    pub(crate) fn group(&self) -> String {
        self.series_at().map_or_else(|| self.release.to_string(), |at| hex(&at))
    }
    fn dir(&self, root: &Path) -> PathBuf {
        place(root).join(self.release.to_string())
    }
    /// The signed list, checked again, because it's been lying on a disk.
    pub(crate) fn list(&self, root: &Path) -> R<(Vec<u8>, Release)> {
        let raw = fs::read(self.dir(root).join("list.json"))?;
        let list = list::open(&raw, self.by)?;
        Ok((raw, list))
    }
    pub(crate) fn held(&self, root: &Path) -> bool {
        self.holds(root).iter().any(|at| at.exists())
    }
    fn holds(&self, root: &Path) -> [PathBuf; 2] {
        [self.dir(root).join(HELD), place(root).join(HELD)]
    }
    /// Where somebody is reading it, counting from 0. Those pages come first.
    pub(crate) fn reading(&self, root: &Path) -> Option<usize> {
        fs::read_to_string(self.dir(root).join(READING)).ok()?.parse().ok()
    }
    pub(crate) fn read_to(&self, root: &Path, page: usize) -> R<()> {
        Ok(fs::write(self.dir(root).join(READING), page.to_string())?)
    }
    /// Says why it can't go on, or that it's moving again. Only words to show, so it doesn't matter if they're lost.
    pub(crate) fn stuck(&self, root: &Path, why: Option<&str>) {
        let at = self.dir(root).join(STUCK);
        let _ = why.map_or_else(|| fs::remove_file(&at), |why| fs::write(&at, why));
    }
    /// Puts it in the queue. It appears whole or not at all.
    pub(crate) fn save(&self, root: &Path, raw: &[u8]) -> R<()> {
        let part = place(root).join(format!("{}-{}", self.release, std::process::id()));
        fs::create_dir_all(&part)?;
        let about = json!({ "by": self.by.to_string(), "from": self.from, "title": self.title, "series": self.series, "turn": self.turn });
        fs::write(part.join("list.json"), raw)?;
        fs::write(part.join("about.json"), about.to_string())?;
        match fs::rename(&part, self.dir(root)) {
            Err(_) if self.dir(root).is_dir() => Ok(fs::remove_dir_all(part)?), // somebody else just asked for it too
            done => Ok(done?),
        }
    }
    fn open(root: &Path, release: Print) -> Option<Note> {
        let raw = fs::read(place(root).join(release.to_string()).join("about.json")).ok()?;
        let v: Value = serde_json::from_slice(&raw).ok()?;
        let text = |name: &str| v[name].as_str().map(String::from);
        let by = PublicKey::read(v["by"].as_str()?)?;
        Some(Note {
            release,
            by,
            from: text("from")?,
            title: text("title")?,
            series: text("series"),
            turn: v["turn"].as_u64()?,
        })
    }
}

/// Everything that's coming, in the order it was asked for.
pub(crate) fn all(root: &Path) -> Vec<Note> {
    let names = fs::read_dir(place(root)).into_iter().flatten().flatten();
    let prints = names.filter_map(|e| Print::read(e.file_name().to_str()?));
    let mut notes: Vec<Note> = prints.filter_map(|p| Note::open(root, p)).collect();
    notes.sort_by_key(|n| (n.turn, n.release.to_string()));
    notes
}
pub(crate) fn find(root: &Path, release: &Print) -> Option<Note> {
    Note::open(root, *release)
}
/// Which of these are really on this disk: waiting here, or already in a chapter you have.
pub(crate) fn have(shelf: &Shelf, prints: impl ExactSizeIterator<Item = Print>) -> R<Have> {
    let mut have = Have::none(prints.len());
    for (n, print) in prints.enumerate() {
        if waiting(&shelf.root, &print) || shelf.holds(&print)? {
            have.add(n);
        }
    }
    Ok(have)
}
pub(crate) fn waiting(root: &Path, print: &Print) -> bool {
    waits(root, print).is_file()
}
/// A page that's waiting, and what kind of picture it is.
pub(crate) fn page(root: &Path, print: &Print) -> Option<(File, u64, Picture)> {
    let at = waits(root, print);
    let mut start = vec![];
    let mut f = File::open(&at).ok()?;
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut f, 64 << 10), &mut start).ok()?;
    Some((f, fs::metadata(at).ok()?.len(), Picture::of(&start)?))
}
/// A page that's waiting, read back and checked. One that went bad is forgotten, so it's fetched again.
pub(crate) fn take(root: &Path, print: &Print) -> R<Option<Vec<u8>>> {
    let at = waits(root, print);
    let Ok(b) = fs::read(&at) else { return Ok(None) };
    if Print::of(&b) == *print {
        return Ok(Some(b));
    }
    gone(fs::remove_file(at))?;
    Ok(None)
}
/// Takes a chapter off the queue. Pages that others are waiting for too are found on the shelf, or fetched again.
pub(crate) fn drop(root: &Path, note: &Note, list: &Release) -> R<()> {
    for p in &list.pages {
        gone(fs::remove_file(waits(root, &p.print)))?;
        gone(fs::remove_file(Part::at(root, &p.print)))?;
    }
    gone(fs::remove_dir_all(note.dir(root)))
}
/// Nothing's coming any more, so nothing is left behind. A folder with something in it stays.
pub(crate) fn tidy(root: &Path) {
    if all(root).is_empty() {
        let _ = fs::remove_file(place(root).join(HELD));
        let _ = fs::remove_dir(place(root).join("pages"));
        let _ = fs::remove_dir(place(root));
    }
}
/// Pauses one group, or everything. `off` carries on again.
pub(crate) fn hold(root: &Path, group: Option<&str>, off: bool) -> R<usize> {
    let (notes, everything) = (all(root), place(root).join(HELD));
    let mine = |n: &&Note| group.is_none_or(|g| n.group() == g);
    if group.is_none() && !off && !notes.is_empty() {
        fs::write(&everything, "")?;
    }
    if off && everything.exists() {
        // Carrying on with one of them leaves the others as they were.
        for n in notes.iter().filter(|n| !mine(n)) {
            fs::write(n.dir(root).join(HELD), "")?;
        }
        gone(fs::remove_file(&everything))?;
    }
    for n in notes.iter().filter(mine).filter(|_| off || group.is_some()) {
        let at = n.dir(root).join(HELD);
        if off { gone(fs::remove_file(at))? } else { fs::write(at, "")? }
    }
    Ok(notes.iter().filter(mine).count())
}

/// One page arriving. Every byte is on the disk as soon as it's here, so it carries on from there after anything.
pub(crate) struct Part {
    file: File,
    size: u64,
    at: PathBuf,
    done: PathBuf,
    /// If either of these is there, somebody paused it.
    held: [PathBuf; 2],
}
impl Part {
    fn at(root: &Path, print: &Print) -> PathBuf {
        place(root).join("pages").join(format!("{print}.part"))
    }
    pub(crate) fn open(root: &Path, note: &Note, print: &Print) -> R<Part> {
        let at = Part::at(root, print);
        fs::create_dir_all(place(root).join("pages"))?;
        let file = OpenOptions::new().create(true).append(true).open(&at)?;
        Ok(Part { size: file.metadata()?.len(), file, at, done: waits(root, print), held: note.holds(root) })
    }
    /// It's all here and it's right. If you have `whole`, it's written in one go.
    pub(crate) fn finish(mut self, whole: Option<&[u8]>) -> R<()> {
        if let Some(whole) = whole {
            self.empty()?;
            self.file.write_all(whole)?;
        }
        Ok(fs::rename(&self.at, &self.done)?)
    }
}
impl Fill for Part {
    fn size(&self) -> u64 {
        self.size
    }
    fn empty(&mut self) -> R<()> {
        self.file.set_len(0)?;
        self.size = 0;
        Ok(())
    }
    fn add(&mut self, some: &[u8]) -> R<()> {
        self.file.write_all(some)?;
        self.size += some.len() as u64;
        if self.held.iter().any(|at| at.exists()) { Err(Stop::Held.into()) } else { Ok(()) }
    }
}
impl Piece for Part {
    fn bytes(&self) -> R<Vec<u8>> {
        Ok(fs::read(&self.at)?)
    }
}

/// One cover on its way: the chapter that's arriving now, and how many of its series come after it.
pub(crate) fn groups(shelf: &Shelf, most: usize) -> R<Vec<Value>> {
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let mut firsts: Vec<Note> = vec![];
    for n in all(&shelf.root) {
        let waiting = groups.entry(n.group()).or_default();
        *waiting += 1;
        if *waiting == 1 {
            firsts.push(n);
        }
    }
    let row = |n: Note| {
        let (_, list) = n.list(&shelf.root)?;
        let have = have(shelf, list.pages.iter().map(|p| p.print))?;
        // A series with a chapter here already has a cover, and that one's whole.
        let here = n.series_at().map(|at| shelf.series_at(&at)).transpose()?.flatten();
        let cover = here.as_ref().and_then(|s| s.cover);
        let cover = cover.or_else(|| list.pages.first().filter(|_| have.has(0)).map(|p| p.print));
        let after = groups.get(&n.group()).map_or(0, |n| n - 1);
        Ok(json!({
            "id": n.group(), "series": n.series, "title": n.title, "release": n.release.to_string(), "after": after,
            "cover": cover.map(|p| p.to_string()), "here": here.as_ref().map_or(0, |s| s.chapters),
            "read": here.map_or(0, |s| s.done),
            "stuck": fs::read_to_string(n.dir(&shelf.root).join(STUCK)).ok(),
            "have": have.count(), "pages": list.pages.len(), "paused": n.held(&shelf.root)
        }))
    };
    firsts.into_iter().take(most).map(row).collect()
}
