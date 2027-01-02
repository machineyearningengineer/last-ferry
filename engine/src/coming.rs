//! Chapters that aren't here yet. Each has a hidden folder with its signed list, and every page that arrives waits beside
//! them under its own fingerprint. What's here is always counted from those files, so nothing can remember it wrongly,
//! and pulling the plug loses nothing. A folder that says `asleep` only wants its list: it wakes up when you open it.
//!
//! Pausing is only a file called `held`. It's your choice on your own disk, so no other ferry is told.
use crate::{
    R, about,
    answers::hex,
    copy::link,
    disk,
    part::Part,
    room, scan,
    shelf::{Away, Found, Opened, Sealed, Shelf, Stamp, same, told},
};
use ferry_core::{
    Fault, Have, Picture, Print, PublicKey, archive,
    format::Release,
    list::{self, List},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::ErrorKind,
    path::{Path, PathBuf},
};

mod opened;
pub(crate) use opened::{opened, opens, rest, unknown, wake};

/// Hidden, so nothing that reads the folder sees half a chapter.
const PLACE: &str = ".ferry-coming";
const HELD: &str = "held";
const ASLEEP: &str = "asleep";
/// Nobody asked for it here. It came from another device of yours, and this is that one's key.
const ITSELF: &str = "itself";
const LIST: &str = "list.json";
const READING: &str = "reading";
/// Why it isn't moving, until somebody tries again.
const STUCK: &str = "stuck";

pub(crate) fn place(root: &Path) -> PathBuf {
    root.join(PLACE)
}
/// Where a page waits until its chapter is whole.
pub(crate) fn waits(root: &Path, print: &Print) -> PathBuf {
    place(root).join("pages").join(print.to_string())
}
/// Gone already is as good as removed.
pub(crate) fn gone(done: std::io::Result<()>) -> R<()> {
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
        let raw = disk::short(&self.at(root), Release::MOST)?;
        if Print::of(&raw) != self.release {
            return Err(Fault::Changed.into());
        }
        let list = list::open(&raw, self.by)?;
        Ok((raw, list))
    }
    pub(crate) fn held(&self, root: &Path) -> bool {
        self.holds(root).iter().any(|at| at.exists()) || self.waits_for_wifi(root)
    }
    /// Only this one, by you.
    pub(crate) fn paused(&self, root: &Path) -> bool {
        self.dir(root).join(HELD).exists()
    }
    /// Whether to stop fetching it: it's paused, or nobody wants more than its list since we looked.
    pub(crate) fn stopped(&self, root: &Path) -> bool {
        self.held(root) || self.dir(root).join(ASLEEP).exists()
    }
    /// It wasn't asked for here, and comes because all of that device's chapters do.
    pub(crate) fn by_itself(&self, root: &Path, key: &str) -> R<()> {
        Ok(fs::write(self.dir(root).join(ITSELF), key)?)
    }
    pub(crate) fn came_by_itself(&self, root: &Path) -> bool {
        self.dir(root).join(ITSELF).exists()
    }
    /// The device it comes from by itself, unless somebody is reading it or paused it.
    pub(crate) fn only_from(&self, root: &Path) -> Option<String> {
        let key = fs::read_to_string(self.dir(root).join(ITSELF)).ok()?;
        (self.reading(root).is_none() && !self.paused(root)).then_some(key)
    }
    /// Nobody here is waiting for it.
    pub(crate) fn idle(&self, root: &Path) -> bool {
        self.came_by_itself(root) && self.reading(root).is_none()
    }
    /// You want it now, whatever it costs.
    pub(crate) fn asked_for(&self, root: &Path) -> R<()> {
        gone(fs::remove_file(self.dir(root).join(ITSELF)))
    }
    pub(crate) fn holds(&self, root: &Path) -> [PathBuf; 2] {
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
    /// Writes it down. It appears whole or not at all. What another device of yours kept from a server never goes in a
    /// folder you share here, not even while it's on its way.
    pub(crate) fn save(&self, shelf: &Shelf, raw: &[u8]) -> R<()> {
        let list: Release = list::open_claimed(raw)?;
        let (root, pages) = (&shelf.root, same(list.files.iter().map(|page| page.print)));
        let apart = shelf.apart(&pages, self.series.as_ref().unwrap_or(&self.title))?;
        let series = apart.as_ref().or(self.series.as_ref());
        let part = place(root).join(format!("{}-{}", self.release, std::process::id()));
        fs::create_dir_all(&part)?;
        let about = json!({ "by": self.by.to_string(), "from": self.from, "title": self.title, "series": series, "turn": self.turn });
        fs::write(part.join(LIST), raw)?;
        if self.asleep {
            fs::write(part.join(ASLEEP), "")?;
        }
        fs::write(part.join("about.json"), about.to_string())?;
        // One that went bad on the disk is replaced.
        if !fs::read(self.at(root)).is_ok_and(|was| Print::of(&was) == self.release) {
            gone(fs::remove_dir_all(self.dir(root)))?;
        }
        match fs::rename(&part, self.dir(root)) {
            Err(_) if self.dir(root).is_dir() => Ok(fs::remove_dir_all(part)?), // somebody else just asked for it too
            done => Ok(done?),
        }
    }
    pub(crate) fn open(root: &Path, release: Print) -> Option<Note> {
        let dir = place(root).join(release.to_string());
        let raw = disk::short(&dir.join("about.json"), 64 << 10).ok()?;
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
    let page = |(i, p): (usize, &ferry_core::format::File)| Found {
        name: format!("{:04}.{}", i + 1, p.kind.ending()),
        print: p.print,
        kind: p.kind.clone(),
        size: told(p),
        bytes: p.bytes,
        start: 0,
        packed: 0,
        squeezed: false,
    };
    let source = link(&note.from).map_or_else(|_| String::new(), |place| place.by.to_string());
    let file = format!("{}.cbz", note.title);
    let lands = note.series.as_ref().map_or_else(|| PathBuf::from(&file), |s| Path::new(s).join(&file));
    Ok(Opened {
        pages: list.files.iter().enumerate().map(page).collect(),
        about: Some(list.about.as_ref().map(about::signed).unwrap_or_default()),
        sealed: Some(Sealed { raw, list }),
        away: Some(Away { lands, asleep: note.asleep, source }),
        ..Opened::default()
    })
}

/// Everything that's coming: what you're reading, what you opened, then the rest in the order it was asked for.
pub(crate) fn all(shelf: &Shelf) -> R<Vec<Note>> {
    let mut notes: Vec<Note> = shelf.coming()?.iter().filter_map(|p| Note::open(&shelf.root, *p)).collect();
    let opened: HashMap<Print, usize> = opened(&shelf.root).into_iter().enumerate().map(|(n, p)| (p, n)).collect();
    let first = |n: &Note| opened.get(&n.release).copied().unwrap_or(usize::MAX);
    notes.sort_by_cached_key(|n| (n.reading(&shelf.root).is_none(), first(n), n.turn, n.release.to_string()));
    Ok(notes)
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
/// The same for somebody else, looked at on the disk first. Another of your devices may delete its own copy because of
/// this, so a file that's gone, was changed or can't be read doesn't count.
pub(crate) fn sure(shelf: &Shelf, pages: &[Found]) -> R<Have> {
    let (mut have, mut seen) = (Have::none(pages.len()), HashMap::new());
    let there = |at: &PathBuf| matches!(room::changing(shelf, at), Ok(false)) && scan::reads(at);
    let mut there = |at: PathBuf| *seen.entry(at).or_insert_with_key(there);
    for (n, page) in pages.iter().enumerate() {
        let waits = fs::metadata(waits(&shelf.root, &page.print));
        if waits.is_ok_and(|m| m.is_file() && m.len() == page.bytes)
            || shelf.holding(&page.print)?.into_iter().any(&mut there)
        {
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
/// A page that's waiting, and what kind of picture it is, if it's one.
pub(crate) fn page(root: &Path, print: &Print) -> Option<(File, u64, Option<Picture>)> {
    let at = waits(root, print);
    let mut start = vec![];
    let mut f = File::open(&at).ok()?;
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut f, 64 << 10), &mut start).ok()?;
    Some((f, fs::metadata(at).ok()?.len(), Picture::of(&start)))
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
    match disk::short(&at, archive::PAGE) {
        Ok(b) if Print::of(&b) == *print => return Ok(Some(b)),
        Err(e) if e.kind() != ErrorKind::FileTooLarge => return Ok(None),
        _ => {}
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
    let list =
        disk::short(&dir.join(LIST), Release::MOST).ok().and_then(|raw| list::open_claimed::<Release>(&raw).ok());
    for p in list.map(|list| list.files).unwrap_or_default() {
        gone(fs::remove_file(waits(root, &p.print)))?;
        gone(fs::remove_file(Part::at(root, &p.print)))?;
    }
    Ok(())
}
/// Nothing's coming any more, so nothing is left behind. A folder with something in it stays.
pub(crate) fn tidy(shelf: &Shelf) -> R<()> {
    if all(shelf)?.is_empty() {
        let _ = fs::remove_file(place(&shelf.root).join(HELD));
        opened::tidy(&shelf.root);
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
        if off {
            gone(fs::remove_file(at))?;
            n.asked_for(root)?;
        } else {
            fs::write(at, "")?;
        }
    }
    if let Some(id) = group.filter(|_| off) {
        opened::chosen(shelf, id)?;
    }
    Ok(notes.iter().filter(mine).count())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Look;
    use ferry_core::archive::Writer;

    #[test]
    fn only_what_is_on_the_disk_now_counts_for_somebody_else() {
        let base = std::env::temp_dir().join(format!("ferry-sure-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, root, at) = (base.join("home"), base.join("shelf"), base.join("shelf/One.cbz"));
        fs::create_dir_all(&root).unwrap();
        let picture = |n: u8| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[n; 99]].concat();
        let (mut w, mut file) = (Writer::default(), vec![]);
        for n in 1..=2 {
            file.extend(w.add(&format!("{n}.png"), &picture(n)).unwrap());
            file.extend(picture(n));
        }
        file.extend(w.finish().unwrap());
        let shelf = Shelf::open(&home, &root).unwrap();
        let look = || {
            fs::write(&at, &file).unwrap();
            scan::scan(&shelf, Look::Again, None).unwrap();
            shelf.pages(&at).unwrap()
        };
        let pages = look();
        let count = || sure(&shelf, &pages).unwrap().count();
        assert_eq!(count(), 2);

        fs::write(&at, &file[1..]).unwrap();
        assert_eq!(count(), 0, "somebody changed it");
        look();
        shelf.hurt(&at, "damaged").unwrap();
        assert_eq!(count(), 0, "it's damaged");
        look();
        assert_eq!(count(), 2);
        fs::remove_file(&at).unwrap();
        assert_eq!(count(), 0, "it's gone");

        // A page that waits for the others counts, but not half of one.
        keep(&root, &pages[0].print, &picture(1)).unwrap();
        assert_eq!(count(), 1);
        keep(&root, &pages[0].print, &picture(1)[1..]).unwrap();
        assert_eq!(count(), 0);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(count(), 0, "the whole folder is gone");
        fs::remove_dir_all(&base).unwrap();
    }
}
