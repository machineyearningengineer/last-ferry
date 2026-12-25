//! Reads a folder. Several hands read and fingerprint at once, and one hand writes down what they found.
use crate::{
    R, about, coming,
    disk::{self, Bytes},
    order,
    shelf::{Found, Opened, Sealed, Shelf, Stamp, told},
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

mod batch;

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
    let kind = picture.into();
    let (name, bytes) = (name.to_string(), b.len() as u64);
    Ok(Found { name, print: Print::of(b), kind, size, bytes, start, packed, squeezed })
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
    unpack(f, len)
}
/// What's in an archive, whatever it's called.
pub(crate) fn unpack(f: &File, len: u64) -> R<Opened> {
    let (mut o, from) = (Opened::default(), Bytes(f, len));
    let mut inside = archive::list(&from)?;
    // The seal comes first, because it says what the files are that we can't open ourselves.
    inside.sort_by_cached_key(|e| (e.name != archive::SEAL, order::key(&e.name)));
    let (mut seal, mut strange) = (None, HashMap::new());
    for e in &inside {
        let b = match e.bytes(&from) {
            Ok(b) => b,
            Err(x) => {
                o.trouble.push(format!("{}: {x}", e.name));
                continue;
            }
        };
        if e.name == archive::SEAL {
            match list::open_claimed::<Release>(&b) {
                Ok(list) => {
                    let some = list.files.iter().filter(|p| p.kind.picture().is_none());
                    strange = some.map(|p| (p.print, (p.kind.clone(), told(p)))).collect();
                    seal = Some(Sealed { raw: b, list });
                }
                Err(_) => o.trouble.push("the seal inside is broken, so nobody can say who published this".into()),
            }
            continue;
        }
        if about::is(&e.name) {
            o.about = Some(about::read(&b));
        }
        if !e.intact(&b) {
            o.trouble.push(format!("{}: was already damaged when Ferry first read it", e.name));
        }
        if let Some((kind, size)) = strange.get(&Print::of(&b)).cloned() {
            let (name, print, bytes) = (e.name.clone(), Print::of(&b), b.len() as u64);
            let (start, packed, squeezed) = (e.start, e.packed, e.squeezed);
            o.pages.push(Found { name, print, kind, size, bytes, start, packed, squeezed });
            continue;
        }
        match page(&b, &e.name, e.start, e.packed, e.squeezed) {
            Ok(found) => o.pages.push(found),
            Err(Fault::NotAPicture) => {} // notes and lists sit next to the pages, and that's fine
            Err(x) => o.trouble.push(format!("{}: {x}", e.name)),
        }
    }
    if let Some(s) = seal {
        // A seal only counts if every page it lists is here, and nothing else is.
        let here: BTreeSet<Print> = o.pages.iter().map(|f| f.print).collect();
        let lost = s.list.files.iter().filter(|p| !here.contains(&p.print)).count();
        if s.fits(&o.pages) {
            // What you wrote down yourself beats what the publisher did.
            o.about = o.about.or_else(|| s.list.about.as_ref().map(about::signed));
            o.sealed = Some(s);
        } else {
            o.trouble.push(match lost {
                0 => "pages were added or moved since the publisher sealed this".into(),
                _ => format!("{lost} of the publisher's pages are missing or changed"),
            });
            o.broken = Some(s.raw);
            o.pages.retain(Found::opens); // only a whole seal can speak for the rest
        }
    }
    o.about.get_or_insert_default();
    if o.pages.is_empty() && o.trouble.is_empty() {
        o.trouble.push("no pictures inside".into());
    }
    Ok(o)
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
    /// Known, but nobody read it, because it was away for some of the time. The next look decides.
    pub(crate) missed: usize,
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
/// What was in it, and what the file was like after that.
type Got = Result<(Opened, Stamp), String>;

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
    scan_with(shelf, look, hands, only, open)
}
fn scan_with(
    shelf: &Shelf,
    look: Look,
    hands: Option<usize>,
    only: Option<&Changes>,
    open: impl Fn(&Path, &File, u64) -> R<Opened> + Sync + panic::RefUnwindSafe,
) -> R<Report> {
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
            let open = &open;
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
        // Anything newer than this is looked at again next time. `only` has already waited longer than that.
        let new = only.is_none().then_some(now - 2_000_000_000);
        let weight = |(_, got): &(&Job, Got)| got.as_ref().map_or(0, |(o, _)| batch::weight(o));
        batch::each(hear, weight, |some| {
            let change = shelf.begin()?;
            for (job, got) in some {
                batch::save(shelf, look, job, got, new, &mut r)?;
            }
            change.commit()
        })?;
        let gone = known.iter().filter(|(at, _)| only.is_none_or(|only| only.get(*at) == Some(&None)));
        // Somebody may have put one back since we looked.
        let (back, gone): (Vec<_>, Vec<_>) = gone.partition(|(at, _)| batch::here(&shelf.root, at));
        r.missed += back.iter().filter(|(at, _)| !coming::is_list(at)).count();
        batch::forget(shelf, &gone, &mut r)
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
