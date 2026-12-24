//! Chapters that aren't here yet. Each has a hidden folder with its signed list, and every page that arrives waits beside
//! them under its own fingerprint. What's here is always counted from those files, so nothing can remember it wrongly,
//! and pulling the plug loses nothing. A folder that says `asleep` only wants its list: it wakes up when you open it.
//!
//! Pausing is only a file called `held`. It's your choice on your own disk, so no other ferry is told.
use crate::{
    R,
    answers::{hex, unhex},
    copy::link,
    line::{Fill, Stop},
    page::Piece,
    shelf::{Away, Found, Opened, Sealed, Shelf, Stamp},
};
use ferry_core::{Fault, Have, Picture, Print, PublicKey, format::Release, list, picture::Size};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Hidden, so nothing that reads the folder sees half a chapter.
const PLACE: &str = ".ferry-coming";
const HELD: &str = "held";
const ASLEEP: &str = "asleep";
const LIST: &str = "list.json";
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
    /// Nobody asked for its pages. They come when you open it.
    pub(crate) asleep: bool,
}
impl Note {
    /// Chapters of one series are shown, paused and carried on together. It's the same id the shelf uses.
    pub(crate) fn group(&self) -> String {
        hex(self.series.as_ref().map_or_else(|| format!("{}.cbz", self.title), |s| format!("{s}/")).as_bytes())
    }
    /// `id` is a series, or this one chapter.
    pub(crate) fn is(&self, id: &str) -> bool {
        self.group() == id || self.release.to_string() == id
    }
    fn dir(&self, root: &Path) -> PathBuf {
        place(root).join(self.release.to_string())
    }
    /// Its list, which stands in for the file until that's here.
    pub(crate) fn at(&self, root: &Path) -> PathBuf {
        self.dir(root).join(LIST)
    }
    /// The signed list, checked again, because it's been lying on a disk.
    pub(crate) fn list(&self, root: &Path) -> R<(Vec<u8>, Release)> {
        let raw = fs::read(self.at(root))?;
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
    pub(crate) fn why(&self, root: &Path) -> Option<String> {
        fs::read_to_string(self.dir(root).join(STUCK)).ok()
    }
    /// Says why it can't go on, or that it's moving again. Only words to show, so it doesn't matter if they're lost.
    pub(crate) fn stuck(&self, root: &Path, why: Option<&str>) {
        let at = self.dir(root).join(STUCK);
        let _ = why.map_or_else(|| fs::remove_file(&at), |why| fs::write(&at, why));
    }
    /// Somebody wants it after all.
    pub(crate) fn wake(&self, shelf: &Shelf) -> R<()> {
        gone(fs::remove_file(self.dir(&shelf.root).join(ASLEEP)))?;
        shelf.wake(&self.release)
    }
    /// Writes it down. It appears whole or not at all.
    pub(crate) fn save(&self, root: &Path, raw: &[u8]) -> R<()> {
        let part = place(root).join(format!("{}-{}", self.release, std::process::id()));
        fs::create_dir_all(&part)?;
        let about = json!({ "by": self.by.to_string(), "from": self.from, "title": self.title, "series": self.series, "turn": self.turn });
        fs::write(part.join(LIST), raw)?;
        if self.asleep {
            fs::write(part.join(ASLEEP), "")?;
        }
        fs::write(part.join("about.json"), about.to_string())?;
        match fs::rename(&part, self.dir(root)) {
            Err(_) if self.dir(root).is_dir() => Ok(fs::remove_dir_all(part)?), // somebody else just asked for it too
            done => Ok(done?),
        }
    }
    fn open(root: &Path, release: Print) -> Option<Note> {
        let dir = place(root).join(release.to_string());
        let raw = fs::read(dir.join("about.json")).ok()?;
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
            asleep: dir.join(ASLEEP).exists(),
        })
    }
}

/// Every list that's waiting, for whoever looks through the folder.
pub(crate) fn lists(root: &Path) -> Vec<(PathBuf, Stamp)> {
    let names = fs::read_dir(place(root)).into_iter().flatten().flatten();
    let lists = names.filter(|e| e.file_name().to_str().and_then(Print::read).is_some()).map(|e| e.path().join(LIST));
    lists.filter_map(|at| Some((at.clone(), Stamp::of(&fs::metadata(at).ok()?)))).collect()
}
/// Whether this is one of those, and not a file of yours.
pub(crate) fn is_list(at: &Path) -> bool {
    at.ends_with(LIST) && at.ancestors().nth(2).is_some_and(|up| up.ends_with(PLACE))
}
/// What a list says will be here, as if it were a file with every page still missing.
pub(crate) fn open(at: &Path) -> R<Opened> {
    let odd = "this isn't a list Ferry wrote";
    let (dir, root) = (at.parent().ok_or(odd)?, at.ancestors().nth(3).ok_or(odd)?);
    let release = dir.file_name().and_then(|n| Print::read(n.to_str()?)).ok_or(odd)?;
    let note = Note::open(root, release).ok_or(odd)?;
    let (raw, list) = note.list(root)?;
    if Print::of(&raw) != release {
        return Err(Fault::Changed.into());
    }
    let side = |n: Option<u64>, or| n.and_then(|n| u32::try_from(n).ok()).unwrap_or(or);
    let page = |(i, p): (usize, &ferry_core::format::Page)| Found {
        name: format!("{:04}.{}", i + 1, p.picture.ending()),
        print: p.print,
        picture: p.picture,
        size: Size { wide: side(p.wide, 1000), tall: side(p.tall, 1467) },
        bytes: p.bytes,
        start: 0,
        packed: 0,
        squeezed: false,
    };
    let source = link(&note.from).map_or_else(|_| String::new(), |place| place.by.to_string());
    let file = format!("{}.cbz", note.title);
    let lands = note.series.as_ref().map_or_else(|| PathBuf::from(&file), |s| Path::new(s).join(&file));
    Ok(Opened {
        pages: list.pages.iter().enumerate().map(page).collect(),
        sealed: Some(Sealed { raw, list }),
        away: Some(Away { lands, asleep: note.asleep, source }),
        ..Opened::default()
    })
}

/// Everything that's coming: what you're reading, then the rest in the order it was asked for.
pub(crate) fn all(shelf: &Shelf) -> R<Vec<Note>> {
    let mut notes: Vec<Note> = shelf.coming()?.iter().filter_map(|p| Note::open(&shelf.root, *p)).collect();
    notes.sort_by_key(|n| (n.reading(&shelf.root).is_none(), n.turn, n.release.to_string()));
    Ok(notes)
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
/// Whether there's a picture to show for this.
pub(crate) fn shows(shelf: &Shelf, print: &Print) -> bool {
    waiting(&shelf.root, print) || shelf.holds(print).unwrap_or(false)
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
/// Keeps one page here for a chapter that isn't.
pub(crate) fn keep(root: &Path, print: &Print, b: &[u8]) -> R<()> {
    let at = waits(root, print);
    fs::create_dir_all(place(root).join("pages"))?;
    Ok(fs::write(at, b)?)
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
/// Forgets a chapter that isn't here, or that has just arrived. Pages that others are waiting for too are found on the
/// shelf, or fetched again.
pub(crate) fn drop(shelf: &Shelf, note: &Note) -> R<()> {
    let root = &shelf.root;
    toss(root, &note.dir(root))?;
    shelf.forget(&note.at(root))?;
    gone(fs::remove_dir_all(note.dir(root)))
}
/// The pages that wait for the list in this folder aren't needed any more.
pub(crate) fn toss(root: &Path, dir: &Path) -> R<()> {
    let list = fs::read(dir.join(LIST)).ok().and_then(|raw| list::open_claimed::<Release>(&raw).ok());
    for p in list.map(|list| list.pages).unwrap_or_default() {
        gone(fs::remove_file(waits(root, &p.print)))?;
        gone(fs::remove_file(Part::at(root, &p.print)))?;
    }
    Ok(())
}
/// Nothing's coming any more, so nothing is left behind. A folder with something in it stays.
pub(crate) fn tidy(shelf: &Shelf) -> R<()> {
    if all(shelf)?.is_empty() {
        let _ = fs::remove_file(place(&shelf.root).join(HELD));
        let _ = fs::remove_dir(place(&shelf.root).join("pages"));
        let _ = fs::remove_dir(place(&shelf.root));
    }
    Ok(())
}
/// Pauses one group, or everything. `off` carries on again.
pub(crate) fn hold(shelf: &Shelf, group: Option<&str>, off: bool) -> R<usize> {
    let root = &shelf.root;
    let (notes, everything) = (all(shelf)?, place(root).join(HELD));
    let mine = |n: &&Note| group.is_none_or(|g| n.is(g));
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
/// Wakes one chapter and `ahead` more after it, or a whole series. Says how many were asleep.
pub(crate) fn wake(shelf: &Shelf, id: &str, ahead: u64) -> R<usize> {
    let mut some = vec![];
    if let Some(mut work) = Print::read(id).map(|p| shelf.work_of(&p)).transpose()?.flatten() {
        some.extend(work.release);
        for _ in 0..ahead.min(20) {
            let Some((next, _)) = shelf.beside(&work)?.1 else { break };
            some.extend(next.release);
            work = next;
        }
    } else if let Some(series) = unhex(id).map(|at| shelf.series_at(&at)).transpose()?.flatten() {
        some = shelf.asleep_in(&series)?;
    }
    let notes: Vec<Note> = some.iter().filter_map(|p| find(&shelf.root, p)).filter(|n| n.asleep).collect();
    for n in &notes {
        n.wake(shelf)?;
        if n.release.to_string() == id && n.reading(&shelf.root).is_none() {
            n.read_to(&shelf.root, 0)?; // somebody has it open, so it comes before anything else
        }
    }
    Ok(notes.len())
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
