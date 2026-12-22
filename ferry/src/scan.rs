//! Reads a folder. Several hands read and fingerprint at once, and one hand writes down what they found.
use crate::{
    R, cbz, no, seal,
    shelf::{Found, Opened, Shelf, Stamp},
};
use std::{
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

const LATER: [&str; 6] = ["cbr", "cb7", "cbt", "rar", "pdf", "epub"];
fn is(p: &Path, any: &[&str]) -> bool {
    p.extension().is_some_and(|e| any.iter().any(|a| e.eq_ignore_ascii_case(a)))
}
pub fn archive(p: &Path) -> bool {
    is(p, &["cbz", "zip"])
}

/// Every file worth opening. Links aren't followed, so a folder can't lead us somewhere else on the disk.
fn walk(root: &Path) -> R<(Vec<(PathBuf, Stamp)>, usize)> {
    let (mut out, mut later, mut todo) = (vec![], 0, vec![root.to_path_buf()]);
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
                todo.push(path)
            } else if m.is_file() {
                if archive(&path) || is(&path, &["jpg", "jpeg", "png", "webp", "avif"]) {
                    out.push((path, Stamp::of(&m)))
                } else if is(&path, &LATER) {
                    later += 1
                }
            }
        }
    }
    Ok((out, later))
}

fn page(b: &[u8], name: &str, start: u64, packed: u64, squeezed: bool, o: &mut Opened) {
    let Some(kind) = cbz::kind(b) else { return };
    if cbz::too_big_to_show(kind, b) {
        o.trouble.push(if name.is_empty() {
            "too many pixels, left out".into()
        } else {
            format!("{name}: too many pixels, left out")
        });
        return;
    }
    o.pages.push(Found {
        name: name.into(),
        page: seal::Page { print: seal::sha(b), kind: kind.into(), bytes: b.len() as u64 },
        start,
        packed,
        squeezed,
    })
}
fn open(path: &Path, f: &File, len: u64) -> R<Opened> {
    let mut o = Opened::default();
    if !archive(path) {
        if len > cbz::PAGE {
            return Err(no("too big for a page"));
        }
        let b = cbz::read_at(f, 0, len)?;
        page(&b, "", 0, len, false, &mut o);
        if o.pages.is_empty() && o.trouble.is_empty() {
            o.trouble.push("not a picture this version can read".into())
        }
        return Ok(o);
    }
    let mut inside = cbz::list(f, len)?;
    inside.sort_by(|a, b| cbz::in_order(&a.name, &b.name));
    for e in &inside {
        let b = match cbz::bytes(f, e.start, e.packed, e.size, e.squeezed) {
            Ok(b) => b,
            Err(x) => {
                o.trouble.push(format!("{}: {x}", e.name));
                continue;
            }
        };
        if e.name == cbz::SEAL {
            o.sealed = Some(b);
            continue;
        }
        if crc32fast::hash(&b) != e.crc {
            o.trouble.push(format!("{}: was already damaged when Ferry first read it", e.name))
        }
        page(&b, &e.name, e.start, e.packed, e.squeezed, &mut o);
    }
    // A seal only counts if it's real, and every page it lists is here.
    if let Some(raw) = &o.sealed {
        let real = seal::claimed(raw)
            .ok_or_else(|| no(""))
            .and_then(|by| seal::signed(raw, &by))
            .and_then(|r| seal::pages(&r));
        let missing = match &real {
            Ok(p) => p.iter().filter(|p| !o.pages.iter().any(|f| f.page.print == p.print)).count(),
            Err(_) => 0,
        };
        if real.is_err() {
            o.trouble.push("the seal inside is broken, so nobody can say who published this".into())
        } else if missing > 0 {
            o.trouble.push(format!("{missing} of the publisher's pages are missing or changed"))
        }
        if real.is_err() || missing > 0 {
            o.sealed = None
        }
    }
    if o.pages.is_empty() && o.trouble.is_empty() {
        o.trouble.push("no pictures inside".into())
    }
    Ok(o)
}

/// Ask the disk itself, not the copy the computer keeps in memory. Otherwise a check could miss real damage.
fn past_the_cache(f: &File) {
    #[cfg(target_vendor = "apple")]
    let _ = rustix::fs::fcntl_nocache(f, true);
    #[cfg(target_os = "linux")]
    let _ = rustix::fs::fadvise(f, 0, None, rustix::fs::Advice::DontNeed);
    #[cfg(not(any(target_vendor = "apple", target_os = "linux")))]
    let _ = f;
}
/// A spinning disk has one arm, so several readers make it slower. Linux says which kind it is.
fn spins(root: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::linux::fs::MetadataExt;
        let Ok(m) = fs::metadata(root) else { return false };
        let (a, b) = (rustix::fs::major(m.st_dev()), rustix::fs::minor(m.st_dev()));
        return ["queue", "../queue"].iter().any(|q| {
            fs::read_to_string(format!("/sys/dev/block/{a}:{b}/{q}/rotational")).is_ok_and(|s| s.trim() == "1")
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = root;
        false
    }
}

/// Read one file that was just written.
pub fn add(shelf: &Shelf, path: &Path) -> R<()> {
    let f = File::open(path)?;
    let mut s = Stamp::of(&f.metadata()?);
    let o = open(path, &f, s.size as u64)?;
    if o.sealed.is_none() {
        return Err(no("what was saved isn't what was sent"));
    }
    s.changed = -1;
    shelf.save(path, s, &o)
}

#[derive(Default)]
pub struct Report {
    pub files: usize,
    pub read: usize,
    pub bytes: u64,
    pub later: usize,
    pub gone: usize,
    pub hands: usize,
    pub took: Duration,
    pub edited: Vec<PathBuf>,
    pub rotten: Vec<(PathBuf, String)>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    New,
    Again,
    Check,
}

pub fn scan(shelf: &Shelf, look: Look, hands: Option<usize>) -> R<Report> {
    let (began, now) = (Instant::now(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_nanos() as i64);
    let (files, later) = walk(&shelf.root)?;
    let mut known = shelf.stamps()?;
    let slow = spins(&shelf.root);
    let hands =
        hands.unwrap_or(if slow { 1 } else { thread::available_parallelism().map_or(4, |n| n.get()).min(8) }).max(1);
    let mut r = Report { files: files.len(), later, hands, ..Report::default() };
    let mut todo: Vec<_> = files
        .into_iter()
        .filter_map(|(p, s)| {
            let old = known.remove(&p);
            (look != Look::New || old != Some(s)).then_some((p, s, old))
        })
        .collect();
    // Biggest first, so nobody is left with a huge file at the end. On a spinning disk, in the order they sit.
    if slow {
        todo.sort_by_key(|t| t.1.inode)
    } else {
        todo.sort_by_key(|t| -t.1.size)
    }
    let next = AtomicUsize::new(0);
    thread::scope(|s| -> R<()> {
        // The channel is short on purpose. If writing falls behind, reading waits, so memory stays flat.
        let (tell, hear) = sync_channel(hands * 2);
        for _ in 0..hands {
            let (tell, todo, next) = (tell.clone(), &todo, &next);
            s.spawn(move || {
                while let Some((path, old, _)) = todo.get(next.fetch_add(1, Relaxed)) {
                    let got = panic::catch_unwind(|| -> R<(Opened, Stamp)> {
                        let f = File::open(path)?;
                        if look == Look::Check {
                            past_the_cache(&f)
                        }
                        let o = open(path, &f, old.size as u64)?;
                        Ok((o, Stamp::of(&f.metadata()?)))
                    })
                    .unwrap_or_else(|_| Err(no("this file confused the opener")));
                    if tell.send((path, got.map_err(|e| e.to_string()))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tell);
        shelf.begin()?;
        let mut saved = Instant::now();
        for (path, got) in hear {
            let (_, was, old) = todo.iter().find(|t| &t.0 == path).expect("from this list");
            let (mut o, mut stamp) = got.unwrap_or_else(|e| (Opened { trouble: vec![e], ..Opened::default() }, *was));
            r.read += 1;
            r.bytes += was.size as u64;
            if look == Look::Check
                && let Some(old) = old
            {
                let before = shelf.pages(path)?;
                if *old != stamp {
                    if before != o.pages {
                        r.edited.push(path.clone())
                    }
                } else if before != o.pages {
                    // Nobody touched this file, but its bytes changed. Keep the old fingerprints, so we know what to fetch.
                    let bad: Vec<_> = before
                        .iter()
                        .filter(|b| !o.pages.contains(b))
                        .map(|b| b.name.clone())
                        .filter(|n| !n.is_empty())
                        .collect();
                    r.rotten.push((path.clone(), bad.join(", ")));
                    continue;
                }
            }
            // Written while we were reading, or so recently that a second change could hide behind the same time. Look again next time.
            if stamp != *was || now - stamp.changed < 2_000_000_000 {
                stamp.changed = -1
            }
            o.trouble.dedup();
            shelf.save(path, stamp, &o)?;
            if saved.elapsed() > Duration::from_secs(1) {
                shelf.commit()?;
                shelf.begin()?;
                saved = Instant::now()
            }
        }
        for path in known.keys() {
            shelf.forget(path)?;
            r.gone += 1
        }
        shelf.commit()
    })?;
    r.took = began.elapsed();
    Ok(r)
}
