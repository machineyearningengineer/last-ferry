//! Reads a folder. Several hands read and fingerprint at once, and one hand writes down what they found.
use crate::{
    R, about, coming,
    disk::{self, Bytes},
    order,
    shelf::{Found, Opened, Sealed, Shelf, Stamp},
};
use ferry_core::{
    Fault, Print, archive,
    format::Release,
    list, picture,
    verdict::{Verdict, judge},
};
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    panic,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc::sync_channel,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

const PICTURES: [&str; 5] = ["jpg", "jpeg", "png", "webp", "avif"];
const LATER: [&str; 6] = ["cbr", "cb7", "cbt", "rar", "pdf", "epub"];

fn is(p: &Path, any: &[&str]) -> bool {
    p.extension().is_some_and(|e| any.iter().any(|a| e.eq_ignore_ascii_case(a)))
}
pub(crate) fn archive(p: &Path) -> bool {
    is(p, &["cbz", "zip"])
}

/// Anything that belongs on a shelf, even if this version can't open it yet.
pub(crate) fn ours(p: &Path) -> bool {
    archive(p) || is(p, &PICTURES) || is(p, &LATER) || about::beside(p)
}
/// Whether there can be pages in it.
pub(crate) fn holds_pages(p: &Path) -> bool {
    archive(p) || is(p, &PICTURES)
}

type Files = Vec<(PathBuf, Stamp)>;
/// Every file worth opening, the ones a later version might, and how many nobody here can read. Links aren't followed, so a folder can't lead us somewhere else on the disk.
pub(crate) fn walk(root: &Path) -> R<(Files, Files, Vec<PathBuf>)> {
    let (mut out, mut later, mut other, mut todo) = (vec![], vec![], vec![], vec![root.to_path_buf()]);
    while let Some(dir) = todo.pop() {
        let inside = match fs::read_dir(&dir) {
            Ok(d) => d,
            Err(e) if dir == root => return Err(e.into()),
            Err(_) => continue,
        };
        for e in inside.flatten() {
            let (path, name) = (e.path(), e.file_name());
            if name.as_encoded_bytes().starts_with(b".") || name == "__MACOSX" {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                todo.push(path);
            } else if m.is_file() && (holds_pages(&path) || about::beside(&path)) {
                out.push((path, Stamp::of(&m)));
            } else if m.is_file() && is(&path, &LATER) {
                later.push((path, Stamp::of(&m)));
            } else {
                other.push(path);
            }
        }
    }
    Ok((out, later, other))
}

/// What one picture is, or why it can't be shown.
fn page(b: &[u8], name: &str, start: u64, packed: u64, squeezed: bool) -> Result<Found, Fault> {
    let (picture, size) = picture::look(b)?;
    let (name, bytes) = (name.to_string(), b.len() as u64);
    Ok(Found { name, print: Print::of(b), picture, size, bytes, start, packed, squeezed })
}
pub(crate) fn open(path: &Path, f: &File, len: u64) -> R<Opened> {
    if coming::is_list(path) {
        return coming::open(path);
    }
    let (mut o, from) = (Opened::default(), Bytes(f, len));
    if about::beside(path) {
        let raw = archive::Source::read(&from, 0, len.min(about::MOST as u64 + 1)).ok_or(Fault::Damaged)?;
        o.about = Some(about::read(&raw));
        return Ok(o);
    }
    if !archive(path) {
        if len > archive::PAGE {
            return Err("too big for a page".into());
        }
        let b = archive::Source::read(&from, 0, len).ok_or(Fault::Damaged)?;
        o.pages.push(page(&b, "", 0, len, false)?);
        return Ok(o);
    }
    let mut inside = archive::list(&from)?;
    inside.sort_by_cached_key(|e| order::key(&e.name));
    let mut seal = None;
    for e in &inside {
        let b = match e.bytes(&from) {
            Ok(b) => b,
            Err(x) => {
                o.trouble.push(format!("{}: {x}", e.name));
                continue;
            }
        };
        if e.name == archive::SEAL {
            seal = Some(b);
            continue;
        }
        if about::is(&e.name) {
            o.about = Some(about::read(&b));
        }
        if !e.intact(&b) {
            o.trouble.push(format!("{}: was already damaged when Ferry first read it", e.name));
        }
        match page(&b, &e.name, e.start, e.packed, e.squeezed) {
            Ok(found) => o.pages.push(found),
            Err(Fault::NotAPicture) => {} // notes and lists sit next to the pages, and that's fine
            Err(x) => o.trouble.push(format!("{}: {x}", e.name)),
        }
    }
    if let Some(raw) = seal {
        match sealed(raw, &o.pages) {
            Ok(s) => {
                // What you wrote down yourself beats what the publisher did.
                o.about = o.about.or_else(|| s.list.about.as_ref().map(about::signed));
                o.sealed = Some(s);
            }
            Err(why) => o.trouble.push(why),
        }
    }
    o.about.get_or_insert_default();
    if o.pages.is_empty() && o.trouble.is_empty() {
        o.trouble.push("no pictures inside".into());
    }
    Ok(o)
}
/// A seal only counts if it's real, and every page it lists is here.
fn sealed(raw: Vec<u8>, pages: &[Found]) -> Result<Sealed, String> {
    let list: Release = list::open_claimed(&raw)
        .map_err(|_| "the seal inside is broken, so nobody can say who published this".to_string())?;
    let here: BTreeSet<Print> = pages.iter().map(|f| f.print).collect();
    match list.files.iter().filter(|p| !here.contains(&p.print)).count() {
        0 => Ok(Sealed { raw, list }),
        n => Err(format!("{n} of the publisher's pages are missing or changed")),
    }
}

/// Reads one file that was just written, and says if it has a real seal.
pub(crate) fn add(shelf: &Shelf, path: &Path) -> R<bool> {
    let f = File::open(path)?;
    let mut s = Stamp::of(&f.metadata()?);
    let o = open(path, &f, s.size as u64)?;
    s.changed = -1;
    let change = shelf.begin()?;
    shelf.save(path, s, &o)?;
    change.commit()?;
    Ok(o.sealed.is_some())
}

#[derive(Default)]
pub(crate) struct Report {
    pub(crate) files: usize,
    pub(crate) read: usize,
    pub(crate) bytes: u64,
    pub(crate) later: usize,
    pub(crate) gone: usize,
    pub(crate) hands: usize,
    pub(crate) took: Duration,
    pub(crate) edited: Vec<PathBuf>,
    pub(crate) damaged: Vec<(PathBuf, Vec<String>)>,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Look {
    /// Only files that changed.
    New,
    /// Every file.
    Again,
    /// Every file, from the disk itself, and compare.
    Check,
}
struct Job {
    path: PathBuf,
    now: Stamp,
    before: Option<Stamp>,
}

/// Every file that isn't as the index has it, and what it's like now. `None` is a file that's gone.
pub(crate) type Changes = HashMap<PathBuf, Option<Stamp>>;
/// What changed since the last scan, without reading any of it. Lists of what's coming look after themselves.
pub(crate) fn changes(shelf: &Shelf) -> R<Changes> {
    let mut known = shelf.stamps()?;
    known.retain(|path, _| !coming::is_list(path));
    let (files, ..) = walk(&shelf.root)?;
    // A drive that isn't plugged in can look like an empty folder. Nobody takes out everything at once by accident.
    if files.is_empty() && !known.is_empty() {
        return Err("The folder is empty now, so what you share stays as it was".into());
    }
    let mut out: Changes =
        files.into_iter().filter(|(at, now)| known.remove(at) != Some(*now)).map(|(at, now)| (at, Some(now))).collect();
    out.extend(known.into_keys().map(|at| (at, None)));
    Ok(out)
}

pub(crate) fn scan(shelf: &Shelf, look: Look, hands: Option<usize>) -> R<Report> {
    scan_only(shelf, look, hands, None)
}
/// The same, for these changes and nothing else. One that has changed again since is left for the next look.
pub(crate) fn scan_only(shelf: &Shelf, look: Look, hands: Option<usize>, only: Option<&Changes>) -> R<Report> {
    let (began, now) = (Instant::now(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_nanos() as i64);
    let (files, later, _) = walk(&shelf.root)?;
    let mut known = shelf.stamps()?;
    let slow = disk::spins(&shelf.root);
    let cores = || thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let hands = hands.unwrap_or_else(|| if slow { 1 } else { cores() }).max(1);
    let mut r = Report { files: files.len(), later: later.len(), hands, ..Report::default() };
    let lists = coming::lists(&shelf.root);
    let mut todo: Vec<Job> = files
        .into_iter()
        .chain(lists)
        .map(|(path, now)| Job { before: known.remove(&path), path, now })
        .filter(|j| only.is_none_or(|only| only.get(&j.path) == Some(&Some(j.now))))
        .filter(|j| (look != Look::New && !coming::is_list(&j.path)) || j.before != Some(j.now))
        .collect();
    // Biggest first, so nobody is left with a huge file at the end. On a spinning disk, in the order they sit.
    todo.sort_by_key(|j| if slow { j.now.inode } else { -j.now.size });

    let next = AtomicUsize::new(0);
    thread::scope(|s| -> R<()> {
        // The channel is short on purpose. If writing falls behind, reading waits, so memory stays flat.
        let (tell, hear) = sync_channel(hands * 2);
        for _ in 0..hands {
            let (tell, todo, next) = (tell.clone(), &todo, &next);
            s.spawn(move || {
                while let Some(job) = todo.get(next.fetch_add(1, Relaxed)) {
                    let read = || -> R<(Opened, Stamp)> {
                        let f = File::open(&job.path)?;
                        if look == Look::Check {
                            disk::past_the_cache(&f);
                        }
                        Ok((open(&job.path, &f, job.now.size as u64)?, Stamp::of(&f.metadata()?)))
                    };
                    let got = panic::catch_unwind(read).unwrap_or_else(|_| Err("this file confused the opener".into()));
                    if tell.send((job, got.map_err(|e| e.to_string()))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tell);
        let mut change = shelf.begin()?;
        let mut saved = Instant::now();
        for (job, got) in hear {
            if got.is_err() && coming::is_list(&job.path) {
                shelf.unfollow()?; // it went bad, so it's fetched again next time
            }
            let (mut o, mut stamp) =
                got.unwrap_or_else(|e| (Opened { trouble: vec![e], ..Opened::default() }, job.now));
            if let Some(note) = o.sealed.as_ref().filter(|_| o.away.is_some()).map(|s| Print::of(&s.raw)) {
                // The plug was pulled after the file was finished, and before its list was put away.
                if shelf.here(&note)? {
                    coming::find(&shelf.root, &note).map(|note| coming::drop(shelf, &note)).transpose()?;
                    continue;
                }
            } else {
                r.read += 1;
                r.bytes += job.now.size as u64;
            }
            if look == Look::Check && job.before.is_some() && !same(shelf, job, stamp, &o, &mut r)? {
                continue;
            }
            // Written while we were reading, or so recently that a second change could hide behind the same time.
            // Look again next time. `only` has already waited longer than that.
            if stamp != job.now || only.is_none() && now - stamp.changed < 2_000_000_000 {
                stamp.changed = -1;
            }
            o.trouble.dedup();
            shelf.save(&job.path, stamp, &o)?;
            if saved.elapsed() > Duration::from_secs(1) {
                change.commit()?;
                change = shelf.begin()?;
                saved = Instant::now();
            }
        }
        for path in known.keys().filter(|at| only.is_none_or(|only| only.get(*at) == Some(&None))) {
            shelf.forget(path)?;
            r.gone += usize::from(!coming::is_list(path));
        }
        shelf.set("known", "1")?;
        change.commit()
    })?;
    r.took = began.elapsed();
    Ok(r)
}
/// Reads one file from the disk itself, and writes down if it went bad. Twice, so one bad read isn't enough. A file that
/// somebody changed, or that isn't there, is for the next look.
pub(crate) fn again(shelf: &Shelf, path: &Path, before: Stamp) -> R<()> {
    let prints = |pages: &[Found]| pages.iter().map(|f| f.print).collect::<Vec<_>>();
    let (was, mut now) = (prints(&shelf.pages(path)?), Opened::default());
    for _ in 0..2 {
        let Ok(f) = File::open(path) else { return Ok(()) };
        disk::past_the_cache(&f);
        now = open(path, &f, before.size as u64).unwrap_or_default();
        if Stamp::of(&f.metadata()?) != before || prints(&now.pages) == was {
            return Ok(());
        }
    }
    let job = Job { path: path.to_path_buf(), now: before, before: Some(before) };
    same(shelf, &job, before, &now, &mut Report::default()).map(drop)
}
/// Compares a file with what was known about it. False means it's damaged, so the old fingerprints are kept. They say
/// what to fetch.
fn same(shelf: &Shelf, job: &Job, stamp: Stamp, now: &Opened, r: &mut Report) -> R<bool> {
    let before = shelf.pages(&job.path)?;
    let prints = |pages: &[Found]| pages.iter().map(|f| f.print).collect::<Vec<_>>();
    match judge(job.before != Some(stamp), &prints(&before), &prints(&now.pages)) {
        Verdict::Same => {}
        Verdict::Edited => r.edited.push(job.path.clone()),
        Verdict::Damaged(which) => {
            let names: Vec<String> = which.iter().filter_map(|i| before.get(*i)).map(|f| f.name.clone()).collect();
            let file = job.path.strip_prefix(&shelf.root).unwrap_or(&job.path).to_string_lossy();
            let some: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).take(5).collect();
            let more = if names.len() > some.len() && !some.is_empty() {
                format!(" and {} more", names.len() - some.len())
            } else {
                String::new()
            };
            let which = if some.is_empty() { more } else { format!(" ({}{more})", some.join(", ")) };
            shelf.hurt(&job.path, &format!("damaged on the disk{which}. Nobody edited it, but its bytes changed"))?;
            shelf.tell("page.damaged", &serde_json::json!({ "file": file, "pages": names }))?;
            r.damaged.push((job.path.clone(), names));
            return Ok(false);
        }
    }
    Ok(true)
}
