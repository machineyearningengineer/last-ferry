//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it
//! at any moment, even halfway through a page, and it carries on from the same byte.
use crate::{
    R,
    coming::{self, Note, Part},
    disk, known,
    line::{Held, Line},
    page::{Lie, People, local},
    scan::{self, Look},
    shelf::Shelf,
    size,
};
use ferry_core::{
    Fault, Print, PublicKey,
    archive::{self, Writer},
    format::{Library, Release},
    http::Thing,
    list::{self, List},
    name,
    verdict::fits,
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
};

const HANDS: usize = 4;
/// Bytes of disk left alone, unless somebody says otherwise.
pub(crate) const KEEP: u64 = 2_000_000_000;
/// How every half-finished file's name begins.
pub(crate) const PART: &str = ".ferry-";

/// What it will take up, with room for the names and lists around the pages.
fn weight(raw: &[u8], list: &Release) -> u64 {
    let pages = list.pages.iter().map(|p| p.bytes.saturating_add(160)).fold(0, u64::saturating_add);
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
    pub(crate) fetched: u64,
    pub(crate) reused: u64,
}

/// `http://HOST/#KEY`. The key is the part that matters: it's how every list is checked.
pub(crate) fn link(text: &str) -> R<(String, PublicKey)> {
    let rest = text.strip_prefix("http://").ok_or("Links start with http:// for now. HTTPS comes next")?;
    let (host, key) = rest
        .split_once('#')
        .and_then(|(host, key)| Some((host.trim_end_matches('/'), PublicKey::read(key)?)))
        .ok_or("That link is missing its key. Copy the whole line that `ferry share` printed")?;
    Ok((if host.contains(':') { host.to_string() } else { format!("{host}:80") }, key))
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
        let (root, (host, key)) = (&self.shelf.root, link(from)?);
        scan::scan(self.shelf, Look::New, None)?;
        let mut line = Line::new(&host);
        let theirs: Library = list::open(&line.get(Thing::Library, Library::MOST)?, key)?;
        done.name = name::clean(&theirs.name);
        let coming = coming::all(root);
        let known: HashSet<Print> = coming.iter().map(|n| n.release).collect();
        let (mut new, mut turn) = (vec![], coming.last().map_or(0, |n| n.turn));
        let (mut need, mut biggest) = (0u64, 0);
        for item in theirs.items {
            if known.contains(&item.release) {
                continue;
            }
            if self.shelf.release(&item.release)?.is_some() {
                done.had += 1;
                continue;
            }
            let raw = line.get(Thing::Release(item.release), Release::MOST)?;
            if Print::of(&raw) != item.release {
                return Err(Fault::Changed.into());
            }
            let list: Release = list::open(&raw, item.from)?;
            let size = weight(&raw, &list);
            (need, biggest, turn) = (need.saturating_add(size), size.max(biggest), turn + 1);
            let (title, series) = (name::clean(&list.title), item.series.map(|s| name::clean(&s)));
            new.push((Note { release: item.release, by: item.from, from: from.into(), title, series, turn }, raw));
        }
        known::remember(self.home, from)?;
        // Pages wait beside the queue until their chapter is whole, so for a moment one of them is here twice.
        room(root, need.saturating_add(biggest), self.keep)?;
        if !new.is_empty() {
            (self.say)(&format!("{} to copy, {}. {} free", new.len(), size(need), size(disk::free(root)?)));
        }
        done.queued = new.len();
        new.iter().try_for_each(|(note, raw)| note.save(root, raw))
    }

    /// Fetches everything that's coming and isn't paused, in the order it was asked for. If somebody can't be reached,
    /// whatever comes from others still arrives.
    pub(crate) fn carry_on(&self, done: &mut Done) -> R<()> {
        let root = &self.shelf.root;
        // One at a time for each folder. Whoever comes second waits, then does whatever is left. A disk that can't do
        // this is still safe, only slower.
        let name = Print::of(root.as_os_str().as_encoded_bytes()).to_string();
        let turn = File::create(self.home.join(format!("{}.copying", name.get(..16).unwrap_or("shelf"))))?;
        let _ = turn.lock();
        sweep(root);
        let (mut why, mut dark): (_, HashMap<String, String>) = (None, HashMap::new());
        loop {
            let before = done.copied;
            for note in coming::all(root) {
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
                        coming::drop(root, &note, &note.list(root)?.1)?;
                    } else {
                        note.stuck(root, Some(&e.to_string()));
                        dark.insert(note.from, e.to_string());
                    }
                    why.get_or_insert(e);
                }
            }
            if done.copied == before {
                coming::tidy(root);
                return why.map_or(Ok(()), Err);
            }
        }
    }

    /// One chapter, from wherever it had got to. If it's paused halfway, what's here stays.
    fn chapter(&self, note: &Note, done: &mut Done) -> R<()> {
        let (shelf, root) = (self.shelf, &self.shelf.root);
        let (raw, list) = note.list(root)?;
        if shelf.release(&note.release)?.is_none() {
            // Signed with the key in the link, so it's really them. Others are only asked if they can't give us a page.
            let others = known::all(self.home).into_iter().filter(|l| *l != note.from);
            let hosts: Vec<String> =
                std::iter::once(note.from.clone()).chain(others).filter_map(|l| Some(link(&l).ok()?.0)).collect();
            let dir = note.series.as_ref().map_or_else(|| root.clone(), |s| root.join(s));
            let to = loop {
                room(root, weight(&raw, &list).saturating_mul(2), self.keep)?; // something else may be filling the disk too
                if !self.gather(note, &list, &hosts, done)? {
                    return Ok(());
                }
                fs::create_dir_all(&dir)?;
                let part = dir.join(format!("{PART}{}.part", std::process::id()));
                if write(root, &part, note, &list, &raw).inspect_err(|_| drop(fs::remove_file(&part)))? {
                    break settle(&part, &dir, &note.title)?;
                }
                fs::remove_file(&part)?; // a page went bad while it waited, so fetch that one again
            };
            File::open(&dir)?.sync_all()?; // the name survives a power cut too
            if !scan::add(shelf, &to)? {
                return Err("what was saved isn't what was sent".into());
            }
            // Somebody may have started reading before it was all here.
            if let (Some(n), Some(work)) = (note.reading(root), shelf.work_of(&note.release)?) {
                shelf.read_to(&work, u32::try_from(n + 1)?, true)?;
            }
            done.copied += 1;
            (self.say)(&format!("  {}", to.strip_prefix(root).unwrap_or(&to).display()));
        }
        coming::drop(root, note, &list)
    }

    /// Pages arrive over a few lines at once, the one being read first. False means somebody paused it.
    fn gather(&self, note: &Note, list: &Release, hosts: &[String], done: &mut Done) -> R<bool> {
        let (root, pages) = (&self.shelf.root, &list.pages);
        let mut asked = ferry_core::Have::none(pages.len());
        let mut seen = HashSet::new();
        for (n, p) in pages.iter().enumerate() {
            if !seen.insert(p.print) || coming::waiting(root, &p.print) {
                asked.add(n);
            }
        }
        let (asked, told) = (Mutex::new(asked), Mutex::new((Ok(true), 0, 0)));
        let next = || {
            let mut asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
            let n = asked.next(note.reading(root).unwrap_or(0))?;
            asked.add(n);
            Some((n, pages.get(n)?))
        };
        let tell = |what: R<(bool, u64)>| {
            let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
            match what {
                Ok((true, n)) => told.2 += n,
                Ok((false, n)) => told.1 += n,
                Err(_) if told.0.is_err() => {}
                Err(e) if e.is::<Held>() => told.0 = Ok(false),
                Err(e) => told.0 = Err(e),
            }
        };
        let fine = || matches!(told.lock().unwrap_or_else(PoisonError::into_inner).0, Ok(true));
        thread::scope(|s| -> R<()> {
            for _ in 0..HANDS.min(pages.len()) {
                let mine = self.shelf.again(self.home)?;
                s.spawn(|| {
                    let (mine, mut people) = (mine, People::new(hosts.iter().map(String::as_str)));
                    while fine() {
                        if note.held(root) {
                            told.lock().unwrap_or_else(PoisonError::into_inner).0 = Ok(false);
                            break;
                        }
                        let Some((n, p)) = next() else { break };
                        let mut one = || -> R<(bool, u64)> {
                            let mut part = Part::open(root, note, &p.print)?;
                            let here = local(&mine, &p.print);
                            if here.is_none() {
                                people.fetch(p, &mut part)?;
                            }
                            part.finish(here.as_deref())?;
                            Ok((here.is_some(), p.bytes))
                        };
                        tell(one().map_err(|e| {
                            if e.is::<Lie>() || e.is::<Held>() {
                                e
                            } else {
                                format!("{}, page {}: {e}", note.title, n + 1).into()
                            }
                        }));
                    }
                });
            }
            Ok(())
        })?;
        let (well, fetched, reused) = told.into_inner().unwrap_or_else(PoisonError::into_inner);
        done.fetched += fetched;
        done.reused += reused;
        well
    }
}

/// Puts the pages in one file, in reading order, with the publisher's seal. False means one of them had gone bad.
fn write(root: &Path, part: &Path, note: &Note, list: &Release, raw: &[u8]) -> R<bool> {
    let (mut out, mut writer) = (BufWriter::with_capacity(1 << 20, File::create(part)?), Writer::default());
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        out.write_all(&writer.add(name, data)?)?;
        Ok(out.write_all(data)?)
    };
    for (i, p) in list.pages.iter().enumerate() {
        let Some(b) = coming::take(root, &p.print)? else { return Ok(false) };
        add(&format!("{:04}.{}", i + 1, p.picture.ending()), &b)?;
    }
    let safe = |c| if "<>&\"".contains(c) { format!("&#{};", c as u32) } else { String::from(c) };
    let title: String = note.title.chars().map(safe).collect();
    let about = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo><Title>{title}</Title><PageCount>{}</PageCount></ComicInfo>",
        list.pages.len()
    );
    add("ComicInfo.xml", about.as_bytes())?;
    add(archive::SEAL, raw)?;
    out.write_all(&writer.finish()?)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(true)
}
/// Gives a finished file its name in one step, without ever replacing something that's already there.
fn settle(part: &Path, dir: &Path, title: &str) -> R<PathBuf> {
    for n in 1..10_000 {
        let to = dir.join(if n == 1 { format!("{title}.cbz") } else { format!("{title} ({n}).cbz") });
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
