//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it
//! at any moment, even halfway through a page, and it carries on from the same byte.
use crate::{
    R, about, answers,
    coming::{self, Note},
    crowd::Dark,
    disk, known,
    line::{Line, Place, Stop},
    page::Lie,
    scan::{self, Look},
    shelf::{Shelf, Stamp, numbered, same},
    size,
};
use ferry_core::{
    Fault, Print, PublicKey,
    archive::{self, Writer},
    format::{Item, Latest, Library, Release},
    http::Thing,
    list::{self, List},
    name,
    verdict::{fits, follows},
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

/// Bytes of disk left alone, unless somebody says otherwise.
pub(crate) const KEEP: u64 = 2_000_000_000;
/// How every half-finished file's name begins.
pub(crate) const PART: &str = ".ferry-";

/// What it will take up, with room for the names and lists around the pages.
fn weight(raw: &[u8], list: &Release) -> u64 {
    let pages = list.files.iter().map(|p| p.bytes.saturating_add(160)).fold(0, u64::saturating_add);
    pages.saturating_add(raw.len() as u64).saturating_add(4096)
}
/// What copying needs to know, wherever it's started from.
pub(crate) struct Copier<'a> {
    pub(crate) shelf: &'a Shelf,
    pub(crate) home: &'a Path,
    /// Bytes of disk to leave alone.
    pub(crate) keep: u64,
    pub(crate) say: &'a dyn Fn(&str),
}
#[derive(Default)]
pub(crate) struct Done {
    pub(crate) name: String,
    pub(crate) queued: usize,
    pub(crate) copied: usize,
    pub(crate) had: usize,
    /// Left out, because you removed them from all your devices.
    pub(crate) gone: usize,
    pub(crate) fetched: u64,
    pub(crate) reused: u64,
}

/// `http://HOST/#KEY`. The key is the part that matters: it's how every list is checked, and how a ferry proves it's the
/// right one. It starts with http so a browser can open it too, but another ferry always asks for a private line. A plain
/// file server can't open one, so its link is `http://HOST/?plain#KEY`.
pub(crate) fn link(text: &str) -> R<Place> {
    let rest = text.strip_prefix("http://").ok_or("Links start with http://")?;
    let (host, by) = rest
        .split_once('#')
        .and_then(|(host, key)| Some((host, PublicKey::read(key)?)))
        .ok_or("That link is missing its key. Copy the whole line that `ferry share` printed")?;
    let (host, plain) = host.strip_suffix("?plain").map_or((host, false), |host| (host, true));
    let host = host.trim_end_matches('/');
    Ok(Place { host: if host.contains(':') { host.to_string() } else { format!("{host}:80") }, by, lock: 0, plain })
}
/// The newest thing this key has signed: a whole shelf, or one release.
pub(crate) fn newest(
    line: &mut Line,
    key: PublicKey,
    seen: Option<&(u8, Latest)>,
) -> R<((u8, Latest), String, Vec<Item>)> {
    // It may be published again between the two questions, and then the first answer points at something that's gone.
    let mut again = true;
    loop {
        let signed: (u8, Latest) = list::open_with(&line.get(Thing::Newest(key), Latest::MOST)?, key)?;
        follows(seen, &signed)?;
        let now = &signed.1;
        let raw = match line.get(Thing::File(now.list), Library::MOST) {
            Err(e) if again && matches!(e.downcast_ref(), Some(Stop::Missing)) => {
                again = false;
                continue;
            }
            raw => raw?,
        };
        if Print::of(&raw) != now.list {
            return Err(Fault::Changed.into());
        }
        return Ok(match list::open::<Library>(&raw, key) {
            Err(Fault::BadList) => {
                let Release { title, .. } = list::open(&raw, key)?;
                let title = Some(title);
                let one =
                    Item { from: key, release: now.list, title, series: None, label: None, date: None, docks: None };
                (signed, one.title.clone().unwrap_or_default(), vec![one])
            }
            theirs => {
                let theirs = theirs?;
                (signed, theirs.name, theirs.items)
            }
        });
    }
}
pub(crate) fn room(dir: &Path, need: u64, keep: u64) -> R<()> {
    let free = disk::free(dir)?;
    if fits(need, keep, free) {
        return Ok(());
    }
    let (need, free, keep) = (size(need), size(free), size(keep));
    Err(format!("This needs {need}, and {free} is free. Ferry always leaves {keep} alone. Nothing was changed").into())
}

impl Copier<'_> {
    /// Asks for everything on somebody's shelf that isn't here. Nothing is fetched yet.
    pub(crate) fn queue(&self, from: &str, done: &mut Done) -> R<()> {
        let (root, mut place) = (&self.shelf.root, link(from)?);
        let key = place.by;
        let seen = known::seen(self.home, key);
        place.lock = seen.as_ref().map_or(0, |(lock, _)| *lock);
        scan::scan(self.shelf, Look::New, None)?;
        let mut line = Line::new(place);
        let (now, name, items) = newest(&mut line, key, seen.as_ref())?;
        done.name = name::clean(&name);
        self.shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        let coming = coming::all(self.shelf)?;
        let known: HashSet<Print> = coming.iter().map(|n| n.release).collect();
        let (mut new, mut woken, mut turn) = (vec![], vec![], coming.last().map_or(0, |n| n.turn));
        let (mut need, mut biggest) = (0u64, 0);
        for item in items {
            if known.contains(&item.release) {
                continue;
            }
            if self.shelf.here(&item.release)? {
                done.had += 1;
                continue;
            }
            if let Some(note) = coming::find(root, &item.release) {
                let (raw, list) = note.list(root)?;
                need = need.saturating_add(weight(&raw, &list));
                woken.push(note);
                continue;
            }
            let raw = line.get(Thing::File(item.release), Release::MOST)?;
            if Print::of(&raw) != item.release {
                return Err(Fault::Changed.into());
            }
            let list: Release = list::open(&raw, item.from)?;
            if self.shelf.removed(&same(list.files.iter().map(|p| p.print)))? {
                done.gone += 1;
                continue;
            }
            let size = weight(&raw, &list);
            (need, biggest, turn) = (need.saturating_add(size), size.max(biggest), turn + 1);
            let (title, series) = (name::clean(&list.title), item.series.map(|s| name::clean(&s)));
            new.push((
                Note { release: item.release, by: item.from, from: from.into(), title, series, turn, asleep: false },
                raw,
            ));
        }
        known::remember(self.home, from, &now)?;
        // Pages wait beside the queue until their chapter is whole, so for a moment one of them is here twice.
        room(root, need.saturating_add(biggest), self.keep)?;
        if !new.is_empty() {
            (self.say)(&format!("{} to copy, {}. {} free", new.len(), size(need), size(disk::free(root)?)));
        }
        done.queued = new.len() + woken.len();
        woken.iter().try_for_each(|note| note.wake(self.shelf))?;
        self.save(&new)
    }

    /// Puts them on the shelf, with none of their pages yet.
    pub(crate) fn save(&self, new: &[(Note, Vec<u8>)]) -> R<()> {
        let root = &self.shelf.root;
        new.iter().try_for_each(|(note, raw)| note.save(root, raw))?;
        self.shelf.begin()?;
        for (note, _) in new {
            let at = note.at(root);
            self.shelf.save(&at, Stamp::of(&fs::metadata(&at)?), &coming::open(&at)?)?;
        }
        self.shelf.commit()
    }

    /// Fetches everything that's coming and isn't paused, in the order it was asked for. If somebody can't be reached,
    /// whatever comes from others still arrives.
    pub(crate) fn carry_on(&self, done: &mut Done) -> R<()> {
        let root = &self.shelf.root;
        // Whoever comes second waits, then does whatever is left. A disk that can't do this is still safe, only slower.
        let turn = turn(self.home, root)?;
        let _ = turn.lock();
        sweep(root);
        let (mut why, mut dark): (_, HashMap<String, String>) = (None, HashMap::new());
        loop {
            let before = done.copied;
            for note in coming::all(self.shelf)? {
                if note.held(root) {
                    continue;
                }
                if let Some(why) = dark.get(&note.from) {
                    note.stuck(root, Some(why));
                    continue;
                }
                note.stuck(root, None);
                if let Err(e) = self.chapter(&note, done) {
                    if e.is::<Lie>() {
                        coming::drop(self.shelf, &note)?;
                    } else {
                        note.stuck(root, Some(&e.to_string()));
                        if e.is::<Dark>() {
                            dark.insert(note.from, e.to_string());
                        }
                    }
                    why.get_or_insert(e);
                }
            }
            if done.copied == before {
                coming::tidy(self.shelf)?;
                return why.map_or(Ok(()), Err);
            }
        }
    }

    /// One chapter, from wherever it had got to. If it's paused halfway, what's here stays.
    fn chapter(&self, note: &Note, done: &mut Done) -> R<()> {
        let (shelf, root) = (self.shelf, &self.shelf.root);
        let (raw, list) = note.list(root)?;
        if !shelf.here(&note.release)? {
            let dir = note.series.as_ref().map_or_else(|| root.clone(), |s| root.join(s));
            let to = loop {
                room(root, weight(&raw, &list).saturating_mul(2), self.keep)?; // something else may be filling the disk too
                if !self.gather(note, &list, done)? {
                    return Ok(());
                }
                fs::create_dir_all(&dir)?;
                let part = dir.join(format!("{PART}{}.part", std::process::id()));
                if write(root, &part, note, &list, &raw).inspect_err(|_| drop(fs::remove_file(&part)))? {
                    // You removed it while it was arriving. Finishing it now would look like you'd put it back.
                    if coming::find(root, &note.release).is_none() {
                        return Ok(fs::remove_file(&part)?);
                    }
                    break settle(&part, &dir, &note.title)?;
                }
                fs::remove_file(&part)?; // a page went bad while it waited, so fetch that one again
            };
            File::open(&dir)?.sync_all()?; // the name survives a power cut too
            if !scan::add(shelf, &to)? {
                return Err("what was saved isn't what was sent".into());
            }
            done.copied += 1;
            (self.say)(&format!("  {}", to.strip_prefix(root).unwrap_or(&to).display()));
        }
        coming::drop(shelf, note)
    }
}

/// Puts the pages in one file, in reading order, with the publisher's seal. False means one of them had gone bad.
fn write(root: &Path, part: &Path, note: &Note, list: &Release, raw: &[u8]) -> R<bool> {
    let (mut out, mut writer) = (BufWriter::with_capacity(1 << 20, File::create(part)?), Writer::default());
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        out.write_all(&writer.add(name, data)?)?;
        Ok(out.write_all(data)?)
    };
    for (i, p) in list.files.iter().enumerate() {
        let Some(b) = coming::take(root, &p.print)? else { return Ok(false) };
        add(&format!("{:04}.{}", i + 1, p.picture.ending()), &b)?;
    }
    let mut about = list.about.as_ref().map(about::signed).unwrap_or_default();
    if about.title.is_empty() {
        about.title.clone_from(&note.title);
    }
    add("ComicInfo.xml", about.write(list.files.len()).as_bytes())?;
    add(archive::SEAL, raw)?;
    out.write_all(&writer.finish()?)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(true)
}
/// Gives a finished file its name in one step, without ever replacing something that's already there.
fn settle(part: &Path, dir: &Path, title: &str) -> R<PathBuf> {
    for n in 1..10_000 {
        let first = dir.join(format!("{title}.cbz"));
        let to = if n == 1 { first } else { numbered(&first, n) };
        // A hard link fails if the name is taken. Some USB sticks can't do links, so there we look first.
        match fs::hard_link(part, &to) {
            Ok(()) => {
                fs::remove_file(part)?;
                return Ok(to);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) if to.exists() => {}
            Err(_) => {
                fs::rename(part, &to)?;
                return Ok(to);
            }
        }
    }
    Err("too many files with that name".into())
}
/// What to hold while adding to a folder or mending what's in it, so that's done one at a time.
pub(crate) fn turn(home: &Path, root: &Path) -> R<File> {
    let name = Print::of(root.as_os_str().as_encoded_bytes()).to_string();
    Ok(File::create(home.join(format!("{}.copying", name.get(..16).unwrap_or("shelf"))))?)
}
/// Takes the turn, or says somebody else has it.
pub(crate) fn busy(turn: &File) -> bool {
    matches!(turn.try_lock(), Err(fs::TryLockError::WouldBlock))
}
/// Half-finished files left by a copy that was cut off. Only names this program makes.
pub(crate) fn sweep(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        match e.file_type() {
            Ok(t) if t.is_dir() => sweep(&e.path()),
            Ok(t) if t.is_file() && n.starts_with(PART) && n.ends_with(".part") => {
                let _ = fs::remove_file(e.path());
            }
            _ => {}
        }
    }
}
