//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it
//! at any moment and run it again.
use crate::{
    R, disk, known,
    line::Line,
    page::{People, local},
    scan::{self, Look},
    shelf::Shelf,
    size,
};
use ferry_core::{
    Fault, Print, PublicKey,
    archive::{self, Writer},
    format::{Library, Page, Release},
    http::Thing,
    list::{self, List},
    name,
    verdict::fits,
};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::sync_channel,
    },
    thread,
};

const HANDS: usize = 4;
/// How every half-finished file's name begins.
pub(crate) const PART: &str = ".ferry-";

struct Job {
    raw: Vec<u8>,
    list: Release,
    title: String,
    dir: PathBuf,
}
impl Job {
    /// What it will take up, with room for the names and lists around the pages.
    fn weight(&self) -> u64 {
        let pages = self.list.pages.iter().map(|p| p.bytes.saturating_add(160)).fold(0, u64::saturating_add);
        pages.saturating_add(self.raw.len() as u64).saturating_add(4096)
    }
}
#[derive(Default)]
pub(crate) struct Done {
    pub(crate) name: String,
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

pub(crate) fn copy(from: &str, root: &Path, home: &Path, keep: u64, say: &dyn Fn(&str)) -> R<Done> {
    let (host, key) = link(from)?;
    fs::create_dir_all(root)?;
    let root = root.canonicalize()?;
    let shelf = Shelf::open(home, &root)?;
    sweep(&root);
    scan::scan(&shelf, Look::New, None)?;

    let mut line = Line::new(&host);
    let theirs: Library = list::open(&line.get(Thing::Library, Library::MOST)?, key)?;
    let (mut jobs, mut done) = (vec![], Done { name: name::clean(&theirs.name), ..Done::default() });
    for item in theirs.items {
        if shelf.release(&item.release)?.is_some() {
            done.had += 1;
            continue;
        }
        let raw = line.get(Thing::Release(item.release), Release::MOST)?;
        if Print::of(&raw) != item.release {
            return Err(Fault::Changed.into());
        }
        let list: Release = list::open(&raw, item.from)?;
        let dir = item.series.map_or_else(|| root.clone(), |s| root.join(name::clean(&s)));
        jobs.push(Job { title: name::clean(&list.title), list, raw, dir });
    }
    // Signed with the key in the link, so it's really them. Others are only asked if they can't give us a page.
    let others = known::all(home).into_iter().filter_map(|l| Some(link(&l).ok()?.0)).filter(|h| *h != host);
    let hosts: Vec<String> = std::iter::once(host.clone()).chain(others).collect();
    known::remember(home, from)?;
    let need = jobs.iter().map(Job::weight).fold(0, u64::saturating_add);
    room(&root, need, keep)?;
    if !jobs.is_empty() {
        say(&format!("{} to copy, {}. {} free", jobs.len(), size(need), size(disk::free(&root)?)));
    }
    for j in &jobs {
        room(&root, j.weight(), keep)?; // something else may be filling the disk too
        fs::create_dir_all(&j.dir)?;
        let part = j.dir.join(format!("{PART}{}.part", std::process::id()));
        let (fetched, reused) = one(j, &part, &shelf, home, &hosts).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })?;
        let to = settle(&part, &j.dir, &j.title)?;
        File::open(&j.dir)?.sync_all()?; // the name survives a power cut too
        if !scan::add(&shelf, &to)? {
            return Err("what was saved isn't what was sent".into());
        }
        // read back from the disk, so its pages can be reused by the next chapter
        done.copied += 1;
        done.fetched += fetched;
        done.reused += reused;
        say(&format!("  {}", to.strip_prefix(&root).unwrap_or(&to).display()));
    }
    Ok(done)
}

/// Pages arrive in any order, from a few lines at once. One hand saves them.
fn one(j: &Job, part: &Path, shelf: &Shelf, home: &Path, hosts: &[String]) -> R<(u64, u64)> {
    let (mut out, mut writer) = (BufWriter::with_capacity(1 << 20, File::create(part)?), Writer::default());
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        out.write_all(&writer.add(name, data)?)?;
        Ok(out.write_all(data)?)
    };
    let pages = &j.list.pages;
    let (next, stop, mut fetched, mut reused) = (AtomicUsize::new(0), AtomicBool::new(false), 0, 0);
    thread::scope(|s| -> R<()> {
        let (tell, hear) = sync_channel::<Result<(usize, &Page, Vec<u8>, bool), String>>(HANDS);
        for _ in 0..HANDS.min(pages.len()) {
            let (tell, next, stop, mine) = (tell.clone(), &next, &stop, shelf.again(home)?);
            s.spawn(move || {
                let mut people = People::new(hosts.iter().map(String::as_str));
                while !stop.load(Relaxed) {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(p) = pages.get(i) else { break };
                    let got = match local(&mine, &p.print) {
                        Some(b) => Ok((i, p, b, true)),
                        None => people.fetch(p).map(|b| (i, p, b, false)),
                    };
                    if tell.send(got.map_err(|e| format!("{}, page {}: {e}", j.title, i + 1))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tell);
        let save = || -> R<()> {
            for got in hear {
                let (i, p, b, had) = got?;
                add(&format!("{:04}.{}", i + 1, p.picture.ending()), &b)?;
                *(if had { &mut reused } else { &mut fetched }) += b.len() as u64;
            }
            Ok(())
        };
        let saved = save();
        stop.store(true, Relaxed);
        saved
    })?;
    let safe = |c| if "<>&\"".contains(c) { format!("&#{};", c as u32) } else { String::from(c) };
    let title: String = j.title.chars().map(safe).collect();
    let about = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo><Title>{title}</Title><PageCount>{}</PageCount></ComicInfo>",
        pages.len()
    );
    add("ComicInfo.xml", about.as_bytes())?;
    add(archive::SEAL, &j.raw)?;
    out.write_all(&writer.finish()?)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok((fetched, reused))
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
