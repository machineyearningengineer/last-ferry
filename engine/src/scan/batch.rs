//! Writes down what was read a little at a time. Somebody who's reading a comic has to be able to save their place in
//! between.
use super::{Got, Job, Look, reads, same};
use crate::{
    R, coming,
    shelf::{Found, GAP, Opened, Shelf, Stamp},
};
use ferry_core::Print;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct Report {
    pub(crate) files: usize,
    pub(crate) read: usize,
    pub(crate) bytes: u64,
    pub(crate) later: usize,
    pub(crate) gone: usize,
    /// Known, but nobody read it, because it was away for some of the time. The next look decides.
    pub(crate) missed: usize,
    /// Even a newly restored file with no previous index entry can need another read.
    pub(crate) incomplete: bool,
    pub(crate) hands: usize,
    pub(crate) took: Duration,
    pub(crate) edited: Vec<PathBuf>,
    pub(crate) damaged: Vec<(PathBuf, Vec<String>)>,
}

const OFTEN: Duration = Duration::from_secs(1);
/// The most that's held in memory before it's written down, in bytes. It's also what keeps each write short.
const MOST: usize = 4 << 20;
/// Even a tiny archive takes a turn in the index. Limit their number independently of their size.
const FILES: usize = 128;

/// The walk already keeps each folder together. Keep that order so fewer writes have to put the same series back
/// in order. Start outliers first so one hand isn't left reading a huge file after the others finish.
pub(super) fn schedule(todo: &mut [Job], slow: bool, hands: usize, first: bool) {
    if slow {
        todo.sort_by_key(|j| j.now.inode);
        return;
    }
    // On a shelf people are already reading, grouping rewrites can make them wait longer to save a page.
    if !first {
        todo.sort_by_key(|j| -i128::from(j.now.size));
        return;
    }
    let bytes: i128 = todo.iter().map(|j| i128::from(j.now.size)).sum();
    // Keep any one remaining file at most an eighth of one hand's share of the bytes.
    let large = bytes / hands as i128 / 8;
    todo.sort_by_key(|j| if i128::from(j.now.size) > large { -i128::from(j.now.size) } else { 0 });
}

/// Nothing's locked while it waits for more to come in, only during `write`. After each one, others get a turn.
pub(super) fn each<T>(
    hear: Receiver<T>,
    weighs: impl Fn(&T) -> usize,
    mut write: impl FnMut(Vec<T>) -> R<()>,
) -> R<()> {
    let mut free = Instant::now();
    while let Ok(first) = hear.recv() {
        let (began, mut held, mut some) = (Instant::now(), weighs(&first), vec![first]);
        while some.len() < FILES
            && held < MOST
            && let Some(left) = OFTEN.checked_sub(began.elapsed())
            && let Ok(next) = hear.recv_timeout(left)
        {
            held += weighs(&next);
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
        r.incomplete = true;
        // Nobody read it, and nobody took it off the shelf either.
        r.missed += usize::from(!coming::is_list(&job.path) && shelf.stamp(&job.path)?.is_some());
        return Ok(());
    };
    if disk != job.now && shelf.stamp(&job.path)? != job.before {
        return Ok(());
    }
    let list = coming::is_list(&job.path);
    // The disk wouldn't give it, which says nothing about the comic. In a check, a bad spot on a disk that still works
    // is damage.
    let unread = match &got {
        Ok((o, _)) => o.unread && (look != Look::Check || !reads(&job.path)),
        Err(e) => e.is::<io::Error>(),
    };
    r.incomplete |= unread;
    // Or it was away when it was opened, and it's back.
    if !list && job.before.is_some() && (unread || (got.is_err() && disk != job.now)) {
        r.missed += 1;
        // Its pages stay on the shelf, but nobody may delete a copy because of them.
        return if got.is_ok_and(|(o, _)| o.unread) { shelf.doubt(&job.path, true) } else { Ok(()) };
    }
    if got.is_err() && list {
        shelf.unfollow()?; // it went bad, so it's fetched again next time
    }
    let (mut o, mut stamp) =
        got.unwrap_or_else(|e| (Opened { trouble: vec![e.to_string()], ..Opened::default() }, job.now));
    if let Some(note) = o.sealed.as_ref().filter(|_| o.away.is_some()).map(|s| Print::of(&s.raw)) {
        // The plug was pulled after the file was finished, and before its list was put away.
        if shelf.here(&note)? {
            return coming::Note::open(&shelf.root, note).map_or(Ok(()), |note| coming::drop(shelf, &note));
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
    // Look again next time, and also if the disk wouldn't give it.
    if unread || o.unread || stamp != job.now || new.is_some_and(|new| stamp.changed > new) {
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
pub(super) fn forget(shelf: &Shelf, gone: &[(&PathBuf, &Stamp)], r: &mut Report, requested: Option<&str>) -> R<()> {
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
    shelf.unset("scanning")?;
    shelf.set("known", "1")?;
    // A later open needs its own walk, even if it came while this one was finishing.
    if r.missed == 0
        && !r.incomplete
        && let Some(name) = requested
        && shelf.requested()?.as_deref() == Some(name)
    {
        shelf.set("looked", name)?;
    }
    change.commit()
}

#[cfg(test)]
mod tests {
    use super::super::{Changes, add, again, open, scan, scan_by};
    use super::*;
    use crate::answers::looks::checked;
    use ferry_core::{
        Kind, SecretKey,
        archive::{self, Writer},
        format::{self, Release},
        list,
    };
    use std::{
        fs::File,
        panic,
        sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            mpsc::sync_channel,
        },
    };

    fn scan_with(
        shelf: &Shelf,
        look: Look,
        hands: Option<usize>,
        only: Option<&Changes>,
        open: impl Fn(&Path, &File, u64) -> R<Opened> + Sync + panic::RefUnwindSafe,
    ) -> R<Report> {
        scan_by(shelf, look, hands, only, open, &|_| Ok(()))
    }

    #[test]
    fn only_the_big_files_jump_the_queue_on_fast_disks() {
        let mut jobs = vec![];
        for folder in 0..8 {
            for file in 1..=10 {
                let size = match (folder, file) {
                    (3, 5) => 200,
                    (7, 9) => 300,
                    _ => file,
                };
                let now = Stamp { size, changed: 0, touched: 0, inode: file * 10 + folder };
                jobs.push(Job { path: PathBuf::from(format!("{folder}/{file}.cbz")), now, before: None });
            }
        }
        schedule(&mut jobs, false, 2, true);
        assert_eq!(jobs.iter().take(2).map(|j| j.now.size).collect::<Vec<_>>(), [300, 200]);
        let ordinary = jobs.iter().skip(2).map(|j| j.path.parent()).collect::<Vec<_>>();
        assert_eq!(ordinary.chunk_by(|a, b| a == b).count(), 8);

        schedule(&mut jobs, false, 2, false);
        assert!(jobs.is_sorted_by_key(|j| -j.now.size));

        schedule(&mut jobs, true, 2, true);
        assert!(jobs.is_sorted_by_key(|j| j.now.inode));
    }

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
    fn only_changed_folders_are_listed_again_but_every_change_is_checked_again() {
        use crate::scan::{Changes, Folders};
        let names = ["still/a.cbz", "move/inside/b.cbz", "old.cbz", "gone.cbz"];
        let (_t, _, shelf) = Temp::with(&names);
        for name in names {
            known(&shelf, name);
        }
        let mut dirs = Folders::default();
        let empty = Changes::new();
        assert!(dirs.changes(&shelf, &empty, true).unwrap().is_empty());
        assert!(dirs.changes(&shelf, &empty, false).unwrap().is_empty());
        assert_eq!(dirs.listed, 0);
        let at = |name: &str| shelf.root.join(name);
        fs::rename(at("move"), at("moved")).unwrap();
        fs::rename(at("old.cbz"), at("new.cbz")).unwrap();
        fs::remove_file(at("gone.cbz")).unwrap();
        cbz(&at("added.cbz"), 5, 100);
        // Even on a disk with coarse timestamps, force a different stamp for the root.
        dirs.changed(&shelf.root);
        let first = dirs.changes(&shelf, &empty, false).unwrap();
        assert_eq!(first.len(), 6);
        assert_eq!(first, Folders::default().changes(&shelf, &empty, true).unwrap());
        assert_eq!(dirs.listed, 3, "the root and the two moved folders");
        cbz(&at("added.cbz"), 6, 200);
        let second = dirs.changes(&shelf, &first, false).unwrap();
        assert_ne!(first[&at("added.cbz")], second[&at("added.cbz")]);
        assert_eq!(second, Folders::default().changes(&shelf, &empty, true).unwrap());
        assert_eq!(dirs.changes(&shelf, &second, false).unwrap(), second);
        super::super::scan_only(&shelf, Look::New, None, Some(&second)).unwrap();
        assert!(dirs.changes(&shelf, &second, false).unwrap().is_empty());
        cbz(&at("still/a.cbz"), 7, 300);
        let edited = dirs.changes(&shelf, &empty, true).unwrap();
        assert_eq!(edited.len(), 1);
        assert_eq!(dirs.changes(&shelf, &edited, false).unwrap(), edited);
    }

    #[test]
    fn failing_to_list_a_folder_isnt_a_second_sighting_of_a_deletion() {
        use crate::scan::{Changes, Folders};
        use std::os::unix::fs::PermissionsExt;
        let (_t, _, shelf) = Temp::with(&["dir/a.cbz", "b.cbz"]);
        let (file, _) = known(&shelf, "dir/a.cbz");
        known(&shelf, "b.cbz");
        let mut dirs = Folders::default();
        fs::remove_file(&file).unwrap();
        let first = dirs.changes(&shelf, &Changes::new(), true).unwrap();
        assert_eq!(first.get(&file), Some(&None));
        let dir = shelf.root.join("dir");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
        let blocked = fs::read_dir(&dir).is_err();
        let second = dirs.changes(&shelf, &first, false);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        if blocked {
            assert!(second.unwrap().is_empty());
        }
        assert_eq!(dirs.changes(&shelf, &Changes::new(), true).unwrap(), first);
    }

    #[test]
    fn a_missing_drive_or_a_link_in_place_of_a_folder_is_never_a_source_of_pages() {
        use crate::scan::{Changes, Folders};
        let (t, _, shelf) = Temp::with(&["dir/a.cbz"]);
        known(&shelf, "dir/a.cbz");
        let mut dirs = Folders::default();
        let empty = Changes::new();
        dirs.changes(&shelf, &empty, true).unwrap();
        let away = t.0.join("away");
        fs::rename(&shelf.root, &away).unwrap();
        assert!(dirs.changes(&shelf, &empty, false).is_err());
        fs::create_dir(&shelf.root).unwrap();
        assert!(dirs.changes(&shelf, &empty, false).is_err());
        std::os::unix::fs::symlink(away.join("dir"), shelf.root.join("dir")).unwrap();
        assert!(dirs.changes(&shelf, &empty, true).is_err());
        fs::remove_file(shelf.root.join("dir")).unwrap();
        fs::remove_dir(&shelf.root).unwrap();
        fs::rename(away, &shelf.root).unwrap();
        assert!(dirs.changes(&shelf, &empty, true).unwrap().is_empty());
    }
    #[test]
    fn only_a_whole_look_can_finish_an_interrupted_one() {
        let (_t, home, shelf) = Temp::with(&["Old.cbz"]);
        let other = shelf.again(&home).unwrap();
        let was = shelf.own("library").unwrap();
        for n in 0..=FILES {
            cbz(&shelf.root.join(format!("{n}.cbz")), n as u8, 100);
        }
        let batches = std::cell::Cell::new(0);
        let fail = |_: &[&Path]| {
            batches.set(batches.get() + 1);
            if batches.get() == 1 {
                return Ok(());
            }
            // The first batch is visible on another connection before this one rolls back.
            assert!(other.complete().is_err());
            Err("stopped during the second batch".into())
        };
        assert!(super::super::scan_along(&shelf, &fail).is_err());
        assert_eq!(batches.get(), 2);
        assert!(super::super::scan_only(&other, Look::New, None, Some(&Changes::new())).is_err());
        assert!(crate::sign::refresh(&other, &home).is_err());
        assert_eq!(other.own("library").unwrap(), was);
        scan(&other, Look::New, Some(1)).unwrap();
        crate::sign::refresh(&shelf, &home).unwrap();
        assert_eq!(shelf.stamps().unwrap().len(), FILES + 2);
        assert_ne!(shelf.own("library").unwrap(), was);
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
                    // All 16 take 4 seconds, and a busy computer can take 2 by itself.
                    assert!(began.elapsed() < Duration::from_secs(3), "it took {:?}", began.elapsed());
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
    /// A drive that comes and goes can be there for the list of files, and not for the files.
    #[test]
    fn comics_that_cant_be_opened_stay_as_they_were() {
        for look in [Look::Again, Look::Check] {
            let (_t, home, shelf) = Temp::with(&["1.cbz", "2.cbz", "3.cbz"]);
            let was = shelf.own("library").unwrap();
            let lose = |path: &Path, f: &File, len| match path.ends_with("1.cbz") {
                true => open(path, f, len),
                false => Err(io::Error::other("the drive isn't answering").into()),
            };
            let r = scan_with(&shelf, look, Some(1), None, lose).unwrap();
            assert_eq!((r.read, r.missed, r.gone, r.damaged.len()), (1, 2, 0, 0));
            for _ in 0..2 {
                crate::sign::refresh(&shelf, &home).unwrap();
                assert!(shelf.own("library").unwrap() == was && shelf.troubles().unwrap().is_empty());
                scan(&shelf, Look::New, Some(1)).unwrap();
            }
        }
    }
    /// The file opens, and then the disk won't give all of it.
    #[test]
    fn a_comic_that_was_only_half_read_stays_unless_a_check_finds_a_bad_spot() {
        let (_t, _, shelf) = Temp::with(&["1.cbz"]);
        let (path, now) = known(&shelf, "1.cbz");
        let pages = shelf.pages(&path).unwrap();
        let half = || Opened { unread: true, trouble: vec!["1.png: damaged file".into()], ..Opened::default() };
        for (look, hurt) in [(Look::New, 0), (Look::Again, 0), (Look::Check, 1)] {
            let (job, mut r) = (Job { path: path.clone(), now, before: Some(now) }, Report::default());
            save(&shelf, look, &job, Ok((half(), now)), None, &mut r).unwrap();
            assert_eq!((r.damaged.len(), r.missed), (hurt, 1 - hurt));
            assert!(shelf.pages(&path).unwrap() == pages);
        }
        // Nothing was known about this one, so the next look has to try again.
        shelf.forget(&path).unwrap();
        let (job, mut r) = (Job { path: path.clone(), now, before: None }, Report::default());
        save(&shelf, Look::New, &job, Ok((half(), now)), None, &mut r).unwrap();
        assert_eq!(shelf.stamp(&path).unwrap().unwrap().changed, -1);
        assert!(r.incomplete);
        let retry = scan(&shelf, Look::New, Some(1)).unwrap();
        assert!(!retry.incomplete && retry.read == 1 && shelf.pages(&path).unwrap() == pages);
    }
    #[test]
    fn an_unread_new_file_keeps_the_startup_request_pending() {
        let (_t, _, shelf) = Temp::with(&["1.cbz"]);
        shelf.forget(&shelf.root.join("1.cbz")).unwrap();
        shelf.request_look().unwrap();
        let request = shelf.requested().unwrap();
        let partial = |_: &Path, _: &File, _: u64| Ok(Opened { unread: true, ..Opened::default() });
        let report = scan_with(&shelf, Look::New, Some(1), None, partial).unwrap();
        assert!(report.incomplete && report.missed == 0);
        assert_ne!(shelf.own("looked").unwrap(), request);
        let retry = scan(&shelf, Look::New, Some(1)).unwrap();
        assert!(!retry.incomplete && retry.read == 1);
        assert_eq!(shelf.own("looked").unwrap(), request);
    }
    /// Another of your devices may delete its own copy because this one says it has every page.
    #[test]
    fn nobody_counts_on_a_comic_until_all_of_it_can_be_read_again() {
        let (_t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
        let ((path, _), (other, _)) = (known(&shelf, "1.cbz"), known(&shelf, "2.cbz"));
        let (pages, others) = (shelf.pages(&path).unwrap(), shelf.pages(&other).unwrap());
        let sure = || [&pages, &others].map(|pages| coming::sure(&shelf, pages).unwrap().count());
        let bad = |at: &Path, f: &File, len| Ok(Opened { unread: at == path, ..open(at, f, len)? });
        let look = |look, touch: bool| {
            if touch {
                File::open(&path).unwrap().set_modified(std::time::SystemTime::now()).unwrap();
            }
            assert_eq!(scan_with(&shelf, look, Some(1), None, bad).unwrap().missed, 1);
            assert!(shelf.pages(&path).unwrap() == pages && shelf.troubles().unwrap().is_empty());
            assert_eq!(sure(), [0, 1]);
        };
        assert_eq!(sure(), [1, 1]);
        look(Look::Again, false);
        scan(&shelf, Look::New, Some(1)).unwrap();
        assert_eq!(sure(), [0, 1], "nothing has read it since");
        scan(&shelf, Look::Again, Some(1)).unwrap();
        assert_eq!(sure(), [1, 1]);
        look(Look::New, true);
        scan(&shelf, Look::New, Some(1)).unwrap();
        assert_eq!(sure(), [1, 1]);
        let (_, now) = known(&shelf, "1.cbz");
        look(Look::Again, false);
        again(&shelf, &path, now).unwrap();
        assert_eq!(sure(), [1, 1], "its turn came to be read again");
    }
    /// A film nobody here can open is only known by its list. If the disk won't give one piece, or the list, the file looks
    /// like a comic with one page.
    #[test]
    fn a_film_stays_whole_when_a_piece_or_its_list_cant_be_read() {
        let (t, _, shelf) = Temp::with(&["1.cbz"]);
        let (path, broken) = (shelf.root.join("1.cbz"), t.0.join("broken.cbz"));
        let picture = shelf.pages(&path).unwrap()[0].page();
        let pieces = [vec![1; 5000], vec![2; 3000]];
        let film = pieces.iter().map(|b| format::File {
            print: Print::of(b),
            kind: Kind::read("video/x-next-year").unwrap(),
            bytes: b.len() as u64,
            wide: None,
            tall: None,
            alt: None,
            whole: None,
        });
        let key = SecretKey::from_bytes([[7; 32]; 2]);
        let list = Release {
            by: key.public(),
            title: "Low Tide".into(),
            number: 1,
            replaces: None,
            note: None,
            was: None,
            docks: vec![],
            files: [picture].into_iter().chain(film).collect(),
            about: None,
        };
        let raw = list::seal(&list, &key).unwrap();
        let old = fs::read(&path).unwrap();
        let page = archive::list(&old[..]).unwrap()[0].bytes(&old[..]).unwrap();
        // Written the same way each time, but `lost` has other bytes.
        let write = |at: &Path, lost: &str| {
            let (mut w, mut file) = (Writer::default(), vec![]);
            for (name, b) in [("1.png", &page), ("2.bin", &pieces[0]), ("3.bin", &pieces[1]), (archive::SEAL, &raw)] {
                let b = if name == lost { vec![0; b.len()] } else { b.clone() };
                file.extend(w.add(name, &b).unwrap());
                file.extend(b);
            }
            file.extend(w.finish().unwrap());
            fs::write(at, file).unwrap();
        };
        write(&path, "");
        known(&shelf, "1.cbz");
        let pages = shelf.pages(&path).unwrap();
        let sure = || coming::sure(&shelf, &pages).unwrap().count();
        assert_eq!((pages.len(), sure()), (3, 3));
        for lost in ["3.bin", archive::SEAL] {
            write(&broken, lost);
            let bad = |at: &Path, _: &File, len| {
                let o = open(at, &File::open(&broken)?, len)?;
                assert!(o.pages.len() == 1 && o.sealed.is_none());
                Ok(Opened { unread: true, ..o })
            };
            assert_eq!(scan_with(&shelf, Look::Again, Some(1), None, bad).unwrap().missed, 1);
            assert!(shelf.pages(&path).unwrap() == pages && shelf.seal_in(&path).unwrap().as_ref() == Some(&raw));
            assert_eq!(sure(), 0, "nobody may delete a film because of this one");
            scan(&shelf, Look::Again, Some(1)).unwrap();
            assert_eq!(sure(), 3);
        }
    }
    #[test]
    fn a_drive_that_leaves_during_a_look_takes_nothing_with_it() {
        for empty in [true, false] {
            let (t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
            fs::remove_file(shelf.root.join("2.cbz")).unwrap();
            let (root, away) = (shelf.root.clone(), t.0.join("away"));
            let leave = |path: &Path, f: &File, len| {
                fs::rename(&root, &away)?;
                if empty {
                    fs::create_dir(&root)?;
                }
                open(path, f, len)
            };
            assert!(scan_with(&shelf, Look::Again, Some(1), None, leave).is_err());
            assert_eq!(names(&shelf), ["1.cbz", "2.cbz"]);
            let _ = fs::remove_dir(&root);
            fs::rename(&away, &root).unwrap();
            scan(&shelf, Look::New, Some(1)).unwrap();
            assert_eq!(names(&shelf), ["1.cbz"], "it's back, and one really was taken out");
        }
    }
    #[test]
    fn a_comic_thats_put_back_just_before_its_forgotten_stays() {
        let (t, _, shelf) = Temp::with(&["1.cbz", "2.cbz"]);
        let ((back, was), (gone, old)) = (known(&shelf, "1.cbz"), known(&shelf, "2.cbz"));
        put_back(&t, &shelf, &back);
        let mut r = Report::default();
        forget(&shelf, &[(&back, &was), (&gone, &old)], &mut r, None).unwrap();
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
    fn even_tiny_files_leave_room_to_save_a_page() {
        let (tell, hear) = sync_channel(129);
        for n in 0..129 {
            tell.send(n).unwrap();
        }
        drop(tell);
        let mut batches = vec![];
        each(
            hear,
            |_| 0,
            |some| {
                batches.push(some.len());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(batches, [128, 1]);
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
