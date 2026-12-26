//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it
//! at any moment, even halfway through a page, and it carries on from the same byte.
use crate::{
    R, about, answers,
    coming::{self, Note},
    crowd::Dark,
    devices, disk,
    invite::SCHEME,
    known,
    line::{Line, Place},
    page::Lie,
    scan::{self, Look},
    shelf::{Shelf, numbered, own, same},
    size,
    theirs::{Odd, chapter, newest},
    way::Way,
};
use ferry_core::{
    Print, PublicKey,
    archive::{self, Writer},
    format::{Item, Release},
    http::Caller,
    name,
    verdict::fits,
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
/// What becomes of each chapter on their shelf. It's always exactly one of these, and each is counted, so the numbers we
/// show add up to what they have.
enum Fate {
    New(Vec<u8>, Box<Release>),
    /// Its list is here. Now somebody wants its pages too, and this is what they take up.
    Asleep(Note, u64),
    Coming,
    Had,
    Gone,
    Unreadable(Odd),
}
#[derive(Default)]
pub(crate) struct Done {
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
    /// Asks for everything on somebody's shelf that isn't here. Nothing is fetched yet.
    pub(crate) fn queue(&self, from: &str, done: &mut Done) -> R<()> {
        let (root, place) = (&self.shelf.root, known::place(self.home, from)?);
        let (key, seen) = (place.by, known::seen(self.home, place.by));
        scan::scan(self.shelf, Look::New, None)?;
        let mut line = Line::new(place.clone());
        line.wait_for_a_place(self.say)?;
        let (now, name, items) = newest(&mut line, self.home, key, seen.as_ref())?;
        devices::hear_first(self.shelf, self.home, from)?;
        done.name = name::clean(&name);
        self.shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        let coming = coming::all(self.shelf)?;
        let known: HashSet<Print> = coming.iter().map(|n| n.release).collect();
        let (mut new, mut woken, mut turn) = (vec![], vec![], coming.last().map_or(0, |n| n.turn));
        let (mut need, mut biggest, mut listed) = (0u64, 0, HashSet::new());
        let theirs: Vec<Print> = items.iter().map(|item| item.release).collect();
        for item in items {
            // One chapter can be in two series there. It's kept once here.
            let fate = if listed.insert(item.release) { self.fate(&mut line, &item, &known)? } else { Fate::Had };
            match fate {
                Fate::New(raw, list) => {
                    let size = weight(&raw, &list);
                    (need, biggest, turn) = (need.saturating_add(size), size.max(biggest), turn + 1);
                    let (title, series) = (name::clean(&list.title), item.series.map(|s| name::clean(&s)));
                    let (release, by, from) = (item.release, item.from, place.link());
                    new.push((Note { release, by, from, title, series, turn, asleep: false }, raw));
                }
                Fate::Asleep(note, size) => {
                    need = need.saturating_add(size);
                    woken.push(note);
                }
                Fate::Coming => done.coming += 1,
                Fate::Had => done.had += 1,
                Fate::Gone => done.gone += 1,
                Fate::Unreadable(odd) => done.unreadable.push(odd),
            }
        }
        known::remember(self.home, &place, &now)?;
        // Pages wait beside the queue until their chapter is whole, so for a moment one of them is here twice.
        room(root, need.saturating_add(biggest), self.keep)?;
        if !new.is_empty() {
            (self.say)(&format!("{} to copy, {}. {} free", new.len(), size(need), size(disk::free(root)?)));
        }
        done.queued = new.len() + woken.len();
        woken.iter().try_for_each(|note| note.wake(self.shelf))?;
        self.save(&new)?;
        self.shelf.lists(&key.to_string(), &theirs)?;
        done.any()
    }

    fn fate(&self, line: &mut Line, item: &Item, known: &HashSet<Print>) -> R<Fate> {
        if known.contains(&item.release) {
            return Ok(Fate::Coming);
        }
        if self.shelf.here(&item.release)? {
            return Ok(Fate::Had);
        }
        // One whose list went bad on the disk is fetched again.
        if let Some(note) = coming::find(&self.shelf.root, &item.release)
            && let Ok((raw, list)) = note.list(&self.shelf.root)
        {
            return Ok(Fate::Asleep(note, weight(&raw, &list)));
        }
        let (raw, list) = match chapter(line, item)? {
            Ok(both) => both,
            Err(odd) => return Ok(Fate::Unreadable(odd)),
        };
        let pages = same(list.files.iter().map(|p| p.print));
        if let Some(work) = self.shelf.by_another(&pages, list.by)? {
            self.shelf.set_twin(&item.release, &pages)?; // so they're asked for its pages too
            let note = work.release.and_then(|print| coming::find(&self.shelf.root, &print));
            let listed = note.map(|note| Fate::Asleep(note, weight(&raw, &list)));
            if let Some(fate) = listed.or(work.here().then_some(Fate::Had)) {
                return Ok(fate);
            }
        }
        Ok(if self.shelf.removed(&pages)? { Fate::Gone } else { Fate::New(raw, Box::new(list)) })
    }

    /// Fetches everything that's coming and isn't paused, in the order it was asked for. If somebody can't be reached,
    /// whatever comes from others still arrives.
    pub(crate) fn carry_on(&self, done: &mut Done) -> R<()> {
        let root = &self.shelf.root;
        // Whoever comes second waits, then does whatever is left. A disk that can't do this is still safe, only slower.
        let turn = turn(self.home, root)?;
        let _ = turn.lock();
        sweep(root);
        let mut dark: HashMap<PublicKey, String> = HashMap::new();
        // Keep the first unresolved error, even if a false list was dropped or a chapter was paused.
        let mut failures = HashMap::new();
        let mut order = 0;
        loop {
            let before = done.copied;
            let mut lines = vec![];
            for note in coming::all(self.shelf)? {
                if note.held(root) {
                    continue;
                }
                let from = link(&note.from).map_or(note.by, |place| place.by);
                if let Some(why) = dark.get(&from) {
                    note.stuck(root, Some(why));
                    continue;
                }
                note.stuck(root, None);
                let copied = done.copied;
                if let Err(e) = self.chapter(&note, done, &mut lines) {
                    if e.is::<Lie>() {
                        coming::drop(self.shelf, &note)?;
                    } else {
                        note.stuck(root, Some(&e.to_string()));
                        if e.is::<Dark>() {
                            dark.insert(from, e.to_string());
                        }
                    }
                    failures.entry(note.release).or_insert((order, e));
                    order += 1;
                } else if done.copied > copied {
                    failures.remove(&note.release);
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
        add(&format!("{:04}.{}", i + 1, p.kind.ending()), &b)?;
    }
    add(about::INSIDE, about::inside(list, &note.title).as_bytes())?;
    add(archive::SEAL, raw)?;
    out.write_all(&writer.finish()?)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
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
