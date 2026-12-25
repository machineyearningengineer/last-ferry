//! Writes down what was read a little at a time. Somebody who's reading a comic has to be able to save their place in
//! between.
use super::{Got, Job, Look, Report, same};
use crate::{
    R, coming,
    shelf::{Found, Opened, Shelf, Stamp},
};
use ferry_core::Print;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    thread,
    time::{Duration, Instant},
};

const OFTEN: Duration = Duration::from_secs(1);
/// The most that's held in memory before it's written down, in bytes. It's also what keeps each write short.
const MOST: usize = 4 << 20;
/// Every file counts for this much more, so there are never too many at once.
const FILE: usize = 4096;
/// Whoever waits for the shelf looks again at least every 100 ms, so it's free for longer than that.
const GAP: Duration = Duration::from_millis(150);

/// Nothing's locked while it waits for more to come in, only during `write`. After each one, others get a turn.
pub(super) fn each<T>(
    hear: Receiver<T>,
    weighs: impl Fn(&T) -> usize,
    mut write: impl FnMut(Vec<T>) -> R<()>,
) -> R<()> {
    let mut free = Instant::now();
    while let Ok(first) = hear.recv() {
        let (began, mut held, mut some) = (Instant::now(), FILE + weighs(&first), vec![first]);
        while held < MOST
            && let Some(left) = OFTEN.checked_sub(began.elapsed())
            && let Ok(next) = hear.recv_timeout(left)
        {
            held += FILE + weighs(&next);
            some.push(next);
        }
        thread::sleep(free.saturating_duration_since(Instant::now()));
        write(some)?;
        free = Instant::now() + GAP;
    }
    thread::sleep(free.saturating_duration_since(Instant::now()));
    Ok(())
}
/// Roughly how much memory this takes.
pub(super) fn weight(o: &Opened) -> usize {
    let pages: usize = o.pages.iter().map(|p| size_of::<Found>() + p.name.len()).sum();
    // A list is held twice: as it was signed, and as it was read.
    let sealed = o.sealed.as_ref().map_or(0, |s| s.raw.len() * 3);
    let about = o.about.as_ref().map_or(0, |a| a.blurb.len() + a.names.iter().map(|(_, n)| n.len()).sum::<usize>());
    pages + sealed + about + o.trouble.iter().map(String::len).sum::<usize>()
}

/// Writes down one file. Anything that changed after `new` could still be changing.
pub(super) fn save(shelf: &Shelf, look: Look, job: &Job, got: Got, new: Option<i64>, r: &mut Report) -> R<()> {
    // It had to wait its turn, so look at the disk again. If the file's gone, or somebody already wrote down what's there
    // instead, they know better.
    let Ok(disk) = fs::metadata(&job.path).map(|m| Stamp::of(&m)) else {
        // Nobody read it, and nobody took it off the shelf either.
        r.missed += usize::from(!coming::is_list(&job.path) && shelf.stamp(&job.path)?.is_some());
        return Ok(());
    };
    if disk != job.now && shelf.stamp(&job.path)? != job.before {
        return Ok(());
    }
    if got.is_err() && disk != job.now && job.before.is_some() && !coming::is_list(&job.path) {
        r.missed += 1; // it was away when it was opened, and it's back
        return Ok(());
    }
    if got.is_err() && coming::is_list(&job.path) {
        shelf.unfollow()?; // it went bad, so it's fetched again next time
    }
    let (mut o, mut stamp) = got.unwrap_or_else(|e| (Opened { trouble: vec![e], ..Opened::default() }, job.now));
    if let Some(note) = o.sealed.as_ref().filter(|_| o.away.is_some()).map(|s| Print::of(&s.raw)) {
        // The plug was pulled after the file was finished, and before its list was put away.
        if shelf.here(&note)? {
            return coming::find(&shelf.root, &note).map_or(Ok(()), |note| coming::drop(shelf, &note));
        }
    } else {
        r.read += 1;
        r.bytes += job.now.size as u64;
    }
    // Compared by its time when it was read. What happened to the file since doesn't explain a bad page.
    if look == Look::Check && job.before.is_some() && !same(shelf, job, stamp, &o, r)? {
        return Ok(());
    }
    if stamp == job.now {
        stamp = disk;
    }
    // Written while we were reading, or so recently that a second change could hide behind the same time.
    // Look again next time.
    if stamp != job.now || new.is_some_and(|new| stamp.changed > new) {
        stamp.changed = -1;
    }
    o.trouble.dedup();
    shelf.save(&job.path, stamp, &o)
}
/// Whether there's a file here with exactly this name. A disk that doesn't care about case also finds it by its old name,
/// so ask the folders what they call it. As in `walk`, links and
/// what a Mac leaves behind don't count.
pub(super) fn here(root: &Path, at: &Path) -> bool {
    let (Ok(name), mut dir) = (at.strip_prefix(root), root.to_path_buf()) else { return false };
    at.is_file()
        && name.iter().all(|part| {
            let real = |e: fs::DirEntry| e.file_name() == part && e.file_type().is_ok_and(|t| !t.is_symlink());
            let found = fs::read_dir(&dir).is_ok_and(|all| all.flatten().any(real));
            dir.push(part);
            found && part != "__MACOSX"
        })
}
/// Forgets files that are gone, with what was known about each. All at once, so a folder that was only half looked at is
/// never taken for one that's known.
pub(super) fn forget(shelf: &Shelf, gone: &[(&PathBuf, &Stamp)], r: &mut Report) -> R<()> {
    let change = shelf.begin()?;
    for (path, was) in gone {
        let (now, comic) = (shelf.stamp(path)?, usize::from(!coming::is_list(path)));
        if now.as_ref() == Some(*was) {
            shelf.forget(path)?;
            r.gone += comic;
        } else if now.is_some() {
            r.missed += comic; // somebody put it back and wrote it down since we looked
        }
    }
    shelf.set("known", "1")?;
    change.commit()
}

#[cfg(test)]
mod tests {
    use super::super::{add, open, scan, scan_with};
    use super::*;
    use crate::answers::checked;
    use ferry_core::archive::Writer;
    use std::{
        fs::File,
        sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            mpsc::sync_channel,
        },
    };

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Temp {
        /// Comics with one page each, the first one the biggest, and a shelf that knows them.
        fn with(names: &[&str]) -> (Temp, PathBuf, Shelf) {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Relaxed);
            let t = Temp(std::env::temp_dir().join(format!("ferry-batch-{}-{n}", std::process::id())));
            let (home, root) = (t.0.join("home"), t.0.join("shelf"));
            for (n, name) in names.iter().enumerate() {
                let at = root.join(name);
                fs::create_dir_all(at.parent().unwrap()).unwrap();
                cbz(&at, n as u8, 9000 - n);
            }
            let shelf = Shelf::open(&home, &root).unwrap();
            scan(&shelf, Look::New, Some(1)).unwrap();
            crate::sign::refresh(&shelf, &home).unwrap();
            (t, home, shelf)
        }
    }
    fn cbz(at: &Path, n: u8, len: usize) {
        let page = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &vec![n; len]].concat();
        let mut w = Writer::default();
        let mut file = w.add("1.png", &page).unwrap();
        file.extend(&page);
        file.extend(w.finish().unwrap());
        fs::write(at, file).unwrap();
    }
    /// Where a comic is, and what the shelf knows about it. From here on the shelf is sure of its time.
    fn known(shelf: &Shelf, name: &str) -> (PathBuf, Stamp) {
        let path = shelf.root.join(name);
        let now = Stamp::of(&fs::metadata(&path).unwrap());
        let o = open(&path, &File::open(&path).unwrap(), now.size as u64).unwrap();
        shelf.save(&path, now, &o).unwrap();
        (path, now)
    }
    /// The same comic, written again as a new file, and added.
    fn put_back(t: &Temp, shelf: &Shelf, at: &Path) {
        fs::copy(at, t.0.join("new")).unwrap();
        fs::rename(t.0.join("new"), at).unwrap();
        add(shelf, at).unwrap();
    }
    fn names(shelf: &Shelf) -> Vec<String> {
        let name = |p: PathBuf| p.strip_prefix(&shelf.root).unwrap().display().to_string();
        let mut all: Vec<_> = shelf.stamps().unwrap().into_keys().map(name).collect();
        all.sort();
        all
    }

    #[test]
    fn your_place_is_saved_while_a_slow_disk_is_read() {
        let names: Vec<String> = (0..16).map(|n| format!("{n}.cbz")).collect();
        let (_t, home, shelf) = Temp::with(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let other = shelf.again(&home).unwrap();
        thread::scope(|s| {
            let reader = s.spawn(move || {
                let work = other.works(&[], 1).unwrap().remove(0);
                for page in 0..20 {
                    let began = Instant::now();
                    other.read_to(&work, page % 2, false).unwrap();
                    assert!(began.elapsed() < Duration::from_secs(1), "it took {:?}", began.elapsed());
                    thread::sleep(Duration::from_millis(150));
                }
            });
            let slow = |at: &Path, f: &File, len| {
                thread::sleep(Duration::from_millis(250));
                open(at, f, len)
            };
            assert_eq!(scan_with(&shelf, Look::Again, Some(1), None, slow).unwrap().read, 16);
            reader.join().unwrap();
        });
    }
    #[test]
    fn a_comic_thats_put_back_during_a_look_stays() {
        let (t, _, shelf) = Temp::with(&["Back.cbz", "Other.cbz", "Gone.cbz"]);
        let (at, away, root) = (shelf.root.join("Back.cbz"), t.0.join("away"), shelf.root.clone());
        fs::rename(&at, &away).unwrap();
        fs::remove_file(root.join("Gone.cbz")).unwrap();
        let undo = |path: &Path, f: &File, len| {
            fs::rename(&away, &at).unwrap();
            open(path, f, len)
        };
        let r = scan_with(&shelf, Look::Again, Some(1), None, undo).unwrap();
        assert_eq!((names(&shelf), r.gone), (vec!["Back.cbz".into(), "Other.cbz".into()], 1));
    }
    /// It's read from a bad disk and waits to be written down. Then somebody mends it.
    #[test]
    fn a_comic_thats_mended_during_a_check_isnt_called_damaged() {
        let (t, _, shelf) = Temp::with(&["1.cbz"]);
        let (path, now) = known(&shelf, "1.cbz");
        let pages = shelf.pages(&path).unwrap();
        let mut bad = open(&path, &File::open(&path).unwrap(), now.size as u64).unwrap();
        bad.pages[0].print = Print::of(b"a bad disk");
        put_back(&t, &shelf, &path);
        let (job, mut r) = (Job { path: path.clone(), now, before: Some(now) }, Report::default());
        save(&shelf, Look::Check, &job, Ok((bad, now)), None, &mut r).unwrap();
        assert!(r.damaged.is_empty() && r.edited.is_empty());
        assert!(shelf.pages(&path).unwrap() == pages && shelf.troubles().unwrap().is_empty());
    }
    /// A backup can do this to a file at any time, and nobody edited it.
    #[test]
    fn a_bad_read_isnt_an_edit_because_somebody_linked_to_the_file() {
        let (t, _, shelf) = Temp::with(&["1.cbz"]);
        let (path, now) = known(&shelf, "1.cbz");
        let pages = shelf.pages(&path).unwrap();
        let mut bad = open(&path, &File::open(&path).unwrap(), now.size as u64).unwrap();
        bad.pages[0].print = Print::of(b"a bad disk");
        fs::hard_link(&path, t.0.join("link")).unwrap();
        let (job, mut r) = (Job { path: path.clone(), now, before: Some(now) }, Report::default());
        save(&shelf, Look::Check, &job, Ok((bad, now)), None, &mut r).unwrap();
        assert_eq!((r.damaged.len(), r.edited.len()), (1, 0));
        assert!(shelf.pages(&path).unwrap() == pages);
    }
    #[test]
    fn a_comic_thats_away_when_its_opened_stays() {
        for look in [Look::Check, Look::Again] {
            let (t, _, shelf) = Temp::with(&["1.cbz"]);
            let (path, now) = known(&shelf, "1.cbz");
            let pages = shelf.pages(&path).unwrap();
            for (from, to) in [(&path, &t.0.join("away")), (&t.0.join("away"), &path)] {
                fs::rename(from, to).unwrap();
            }
            let (job, mut r) = (Job { path: path.clone(), now, before: Some(now) }, Report::default());
            save(&shelf, look, &job, Err("gone".into()), None, &mut r).unwrap();
            assert!(shelf.pages(&path).unwrap() == pages && shelf.troubles().unwrap().is_empty());
            assert_eq!((r.missed, r.read, r.damaged.len(), r.edited.len()), (1, 0, 0, 0));
        }
    }
    #[test]
    fn a_comic_thats_put_back_just_before_its_forgotten_stays() {
        let (t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
        let ((back, was), (gone, old)) = (known(&shelf, "1.cbz"), known(&shelf, "2.cbz"));
        put_back(&t, &shelf, &back);
        let mut r = Report::default();
        forget(&shelf, &[(&back, &was), (&gone, &old)], &mut r).unwrap();
        assert_eq!((names(&shelf), r.gone, r.missed), (vec!["1.cbz".into()], 1, 1));
    }
    /// Three are there when the check starts. Then a drive drops one, and somebody takes another off the shelf.
    #[test]
    fn a_check_that_couldnt_find_a_comic_doesnt_say_all_is_well() {
        let (_t, home, shelf) = Temp::with(&["1.cbz", "2.cbz", "3.cbz"]);
        let (root, first) = (shelf.root.clone(), shelf.root.join("1.cbz"));
        let lose = |path: &Path, f: &File, len| {
            if path == first {
                fs::remove_file(root.join("2.cbz"))?;
                fs::remove_file(root.join("3.cbz"))?;
                Shelf::open(&home, &root)?.forget(&root.join("3.cbz"))?;
            }
            open(path, f, len)
        };
        let r = scan_with(&shelf, Look::Check, Some(1), None, lose).unwrap();
        assert_eq!((names(&shelf), r.missed, r.gone), (vec!["1.cbz".into(), "2.cbz".into()], 1, 0));
        let said = checked(&shelf, &r).unwrap();
        assert!(!said.well && !said.text.contains("Every page is what it was"), "{}", said.text);
        assert!(shelf.own("checked").unwrap().is_none() && r.damaged.is_empty());
        assert!(said.data["missed"] == 1 && said.data["gone"] == 0, "{}", said.data);
        // Next time it's gone from the start, like any file somebody deleted.
        let r = scan(&shelf, Look::Check, Some(1)).unwrap();
        assert!((r.missed, r.gone) == (0, 1) && checked(&shelf, &r).unwrap().well);
    }
    #[test]
    fn a_check_that_skipped_a_comic_doesnt_say_all_is_well() {
        let (t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
        let (at, away) = (shelf.root.join("2.cbz"), t.0.join("away"));
        fs::rename(&at, &away).unwrap();
        let undo = |path: &Path, f: &File, len| {
            fs::rename(&away, &at).unwrap();
            open(path, f, len)
        };
        let r = scan_with(&shelf, Look::Check, Some(1), None, undo).unwrap();
        let said = checked(&shelf, &r).unwrap();
        assert_eq!((names(&shelf).len(), r.missed, r.gone, said.well), (2, 1, 0, false), "{}", said.text);
        assert!(shelf.own("checked").unwrap().is_none());
    }
    /// A look never goes in there, so asking for another check wouldn't help.
    #[test]
    fn a_comic_where_nobody_looks_doesnt_hold_up_every_check() {
        let (_t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
        let (dir, was) = (shelf.root.join("__MACOSX"), shelf.root.join("2.cbz"));
        fs::create_dir(&dir).unwrap();
        fs::rename(&was, dir.join("2.cbz")).unwrap();
        add(&shelf, &dir.join("2.cbz")).unwrap();
        scan(&shelf, Look::New, Some(1)).unwrap();
        let r = scan(&shelf, Look::Check, Some(1)).unwrap();
        assert!(r.missed == 0 && names(&shelf) == ["1.cbz"] && checked(&shelf, &r).unwrap().well);
    }
    #[test]
    fn whoever_waits_gets_a_turn_after_the_last_one_too() {
        let (tell, hear) = sync_channel(1);
        tell.send(()).unwrap();
        drop(tell);
        let mut wrote = Instant::now();
        each(
            hear,
            |()| 0,
            |_| {
                wrote = Instant::now();
                Ok(())
            },
        )
        .unwrap();
        assert!(wrote.elapsed() >= GAP);
    }
    #[test]
    fn a_new_name_that_only_differs_in_case_leaves_no_old_one() {
        let (_t, _, shelf) = Temp::with(&["one.cbz", "a/two.cbz"]);
        for (old, new) in [("one.cbz", "One.cbz"), ("a", "A")] {
            // Some disks think it's already called that, so it takes two steps.
            fs::rename(shelf.root.join(old), shelf.root.join("between")).unwrap();
            fs::rename(shelf.root.join("between"), shelf.root.join(new)).unwrap();
        }
        scan(&shelf, Look::New, Some(1)).unwrap();
        assert_eq!(names(&shelf), ["A/two.cbz", "One.cbz"]);
    }
    #[test]
    fn a_slow_file_doesnt_hold_up_the_ones_before_it() {
        let (tell, hear) = sync_channel(9);
        let (began, mut wrote) = (Instant::now(), vec![]);
        thread::scope(|s| {
            s.spawn(move || {
                for (n, wait) in [(MOST / 2, 0), (MOST / 2, 0), (1, 0), (2, 2000)] {
                    thread::sleep(Duration::from_millis(wait));
                    tell.send(n).unwrap();
                }
            });
            each(
                hear,
                |n| *n,
                |some| {
                    wrote.push((some, began.elapsed()));
                    Ok(())
                },
            )
            .unwrap();
        });
        let (some, when): (Vec<_>, Vec<_>) = wrote.into_iter().unzip();
        assert_eq!(some, [vec![MOST / 2, MOST / 2], vec![1], vec![2]]);
        assert!(when[1] - when[0] >= GAP && when[1] < Duration::from_millis(1900), "{when:?}");
    }
}
