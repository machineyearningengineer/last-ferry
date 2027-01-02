//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it
//! at any moment, even halfway through a page, and it carries on from the same byte.
mod exact;
pub(crate) use exact::Exact;
mod queue;

use crate::{
    R, about,
    coming::{self, Note},
    crowd::Dark,
    disk,
    invite::SCHEME,
    line::{Line, Place},
    page::Lie,
    scan,
    shelf::{Shelf, numbered, own},
    size,
    theirs::Odd,
    way::Way,
};
use ferry_core::{
    Print, PublicKey,
    archive::{self, Writer},
    format::Release,
    http::Caller,
    verdict::fits,
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// Bytes of disk left alone, unless somebody says otherwise.
pub(crate) const KEEP: u64 = 2_000_000_000;
/// Long enough for whoever waits for a turn to take it.
const MOMENT: Duration = Duration::from_millis(20);
/// How every half-finished file's name begins.
pub(crate) const PART: &str = ".ferry-";

/// What it will take up, with room for the names and lists around the pages.
pub(crate) fn weight(raw: &[u8], list: &Release) -> u64 {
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
    pub(crate) page: Option<usize>,
    pub(crate) fallback_used: bool,
    pub(crate) name: String,
    pub(crate) queued: usize,
    pub(crate) copied: usize,
    pub(crate) had: usize,
    /// Asked for before, and still on their way.
    pub(crate) coming: usize,
    /// Left out, because you removed them from all your devices.
    pub(crate) gone: usize,
    pub(crate) unreadable: Vec<Odd>,
    pub(crate) fetched: u64,
    pub(crate) reused: u64,
}

/// An invitation is `ferry://HOST/?invite=SECRET#KEY`. The key is how every list is checked, and how a ferry proves it's the
/// right one. The secret is how you prove they let you in. A public shelf doesn't need one, so its link is `http://HOST/#KEY`,
/// and a browser can open it too. Another ferry always asks for a private line. A plain file server can't open one, so its
/// link is `http://HOST/?plain#KEY`.
pub(crate) fn link(text: &str) -> R<Place> {
    let invited = text.strip_prefix(SCHEME);
    let rest = invited.or_else(|| text.strip_prefix("http://")).ok_or("Links start with ferry:// or http://")?;
    let (host, by) = rest
        .split_once('#')
        .and_then(|(host, key)| Some((host, PublicKey::read(key)?)))
        .ok_or("That link is missing its key. Copy the whole link they gave you")?;
    let (host, way, plain) = match (invited, host.split_once('?')) {
        (Some(_), Some((_, rest))) if rest.starts_with("pair=") => {
            return Err("That link pairs two devices of yours. Use `ferry join`".into());
        }
        (Some(_), Some((_, rest))) if rest.starts_with("member=") => {
            return Err("That link is for a community. Use `ferry community-join`".into());
        }
        (Some(_), Some((host, rest))) => {
            let secret = rest.strip_prefix("invite=").and_then(Print::read);
            (host, Some(secret.ok_or("That invitation is damaged. Copy the whole link they gave you")?), false)
        }
        (Some(_), None) => return Err("That invitation is damaged. Copy the whole link they gave you".into()),
        (None, Some((host, "plain"))) => (host, None, true),
        (None, _) => (host, None, false),
    };
    let (host, way) = (host.trim_end_matches('/'), way.map(|secret| Way::from_link(Caller::Guest, secret)));
    Ok(Place {
        fallback: None,
        host: if host.contains(':') { host.to_string() } else { format!("{host}:80") },
        by,
        lock: 0,
        plain,
        way,
    })
}
impl Done {
    /// A shelf where some of it can't be read is still a shelf. One where nothing can is a fault.
    pub(crate) fn any(&self) -> R<()> {
        match self.unreadable.first() {
            Some(Odd { title, why }) if self.queued + self.had + self.coming + self.gone == 0 => {
                Err(format!("Nothing there could be read. {title}: {why}").into())
            }
            _ => Ok(()),
        }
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
    /// Fetches everything that's coming and isn't paused, in the order it was asked for. If somebody can't be reached,
    /// whatever comes from others still arrives.
    pub(crate) fn carry_on(&self, done: &mut Done) -> R<()> {
        self.carry_selected(done, &|_| true, false)
    }
    /// The same for some of it. What you open meanwhile is next. With `yields`, whoever asked for something gets a turn after
    /// each chapter.
    pub(crate) fn carry_selected(&self, done: &mut Done, only: &dyn Fn(&Note) -> bool, yields: bool) -> R<()> {
        let root = &self.shelf.root;
        // Whoever comes second waits, then does whatever is left. A disk that can't do this is still safe, only slower.
        let turn = turn(self.home, root)?;
        let _ = turn.lock();
        sweep(root);
        // Who can't be reached, and whether that was for something nobody opened. Something you open is always tried.
        let mut dark: HashMap<(PublicKey, bool), String> = HashMap::new();
        // Keep the first unresolved error, even if a false list was dropped or a chapter was paused.
        let mut failures = HashMap::new();
        let mut order = 0;
        loop {
            let before = done.copied;
            let (mut lines, mut tried) = (vec![], HashSet::new());
            let mut all = coming::all(self.shelf)?.into_iter().map(|note| note.release);
            loop {
                let mut next = |release| {
                    let note = Note::open(root, release).filter(|n| only(n) && !n.stopped(root))?;
                    tried.insert(release).then_some(note)
                };
                let Some(note) = coming::opened(root).into_iter().find_map(&mut next).or_else(|| all.find_map(next))
                else {
                    break;
                };
                let itself = note.came_by_itself(root);
                let from = link(&note.from).map_or(note.by, |place| place.by);
                if let Some(why) = dark.get(&(from, itself)).or_else(|| dark.get(&(from, false)).filter(|_| itself)) {
                    note.stuck(root, Some(why));
                    continue;
                }
                note.stuck(root, None);
                let copied = done.copied;
                if let Err(e) = self.chapter(&note, done, &mut lines) {
                    if e.is::<Lie>() {
                        self.shelf.had(&note.release)?;
                        coming::drop(self.shelf, &note)?;
                    } else {
                        note.stuck(root, Some(&e.to_string()));
                        if e.is::<Dark>() {
                            dark.insert((from, itself), e.to_string());
                        }
                    }
                    failures.entry(note.release).or_insert((order, e));
                    order += 1;
                } else if done.copied > copied {
                    failures.remove(&note.release);
                }
                if yields && turn.unlock().is_ok() {
                    thread::sleep(MOMENT);
                    let _ = turn.lock();
                }
            }
            if done.copied == before {
                coming::tidy(self.shelf)?;
                let first = failures.into_values().min_by_key(|(order, _)| *order);
                return first.map_or(Ok(()), |(_, e)| Err(e));
            }
        }
    }

    /// One chapter, from wherever it had got to. If it's paused halfway, what's here stays.
    fn chapter(&self, note: &Note, done: &mut Done, lines: &mut Vec<Line>) -> R<()> {
        let (shelf, root) = (self.shelf, &self.shelf.root);
        let (raw, list) = note.list(root)?;
        if !shelf.here(&note.release)? {
            let dir = note.series.as_ref().map_or_else(|| root.clone(), |s| root.join(s));
            let to = loop {
                room(root, weight(&raw, &list).saturating_mul(2), self.keep)?; // something else may be filling the disk too
                if !self.gather(note, &list, done, lines)? {
                    return Ok(());
                }
                fs::create_dir_all(&dir)?;
                let part = dir.join(format!("{PART}{}.part", std::process::id()));
                let file = File::create_new(&part)?;
                if write(root, file, note, &list, &raw).inspect_err(|_| drop(fs::remove_file(&part)))? {
                    // You removed it while it was arriving. Finishing it now would look like you'd put it back.
                    if coming::Note::open(root, note.release).is_none() {
                        return Ok(fs::remove_file(&part)?);
                    }
                    break settle(&part, &dir, &note.title)?;
                }
                fs::remove_file(&part)?; // a page went bad while it waited, so fetch that one again
            };
            disk::sync(&File::open(&dir)?)?; // the name survives a power cut too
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
fn write(root: &Path, file: File, note: &Note, list: &Release, raw: &[u8]) -> R<bool> {
    let (mut out, mut writer) = (BufWriter::with_capacity(1 << 20, file), Writer::default());
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        out.write_all(&writer.add(name, data)?)?;
        Ok(out.write_all(data)?)
    };
    for (i, p) in list.files.iter().enumerate() {
        let Some(b) = coming::take(root, &p.print)? else { return Ok(false) };
        add(&format!("{:04}.{}", i + 1, p.kind.ending()), &b)?;
    }
    add(about::INSIDE, about::inside(list, &note.title).as_bytes())?;
    add(archive::SEAL, raw)?;
    out.write_all(&writer.finish()?)?;
    disk::sync(&out.into_inner().map_err(|e| e.into_error())?)?;
    Ok(true)
}
/// Gives a finished file its name in one step, without ever replacing something that's already there.
pub(crate) fn settle(part: &Path, dir: &Path, title: &str) -> R<PathBuf> {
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
    Ok(File::create(home.join(format!("{}.copying", own::called(&home.canonicalize()?, root))))?)
}
/// Takes the turn, or says somebody else has it.
pub(crate) fn busy(turn: &File) -> bool {
    matches!(turn.try_lock(), Err(fs::TryLockError::WouldBlock))
}
/// Copy and keep write a process ID. Repair adds a zero-based sequence number.
/// Require the exact decimal spelling the writers use, including integer bounds.
fn leftover(name: &str) -> bool {
    let Some(body) = name.strip_prefix(PART).and_then(|s| s.strip_suffix(".part")) else { return false };
    let pid = match body.split_once('-') {
        None => body,
        Some((pid, sequence)) if sequence.parse::<usize>().is_ok_and(|n| n.to_string() == sequence) => pid,
        Some(_) => return false,
    };
    pid.parse::<u32>().is_ok_and(|n| n != 0 && n.to_string() == pid)
}
/// Half-finished files left by a copy that was cut off. Only names this program makes.
pub(crate) fn sweep(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        match e.file_type() {
            Ok(t) if t.is_dir() => sweep(&e.path()),
            Ok(t) if t.is_file() && name.to_str().is_some_and(leftover) => {
                let _ = fs::remove_file(e.path());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
