//! Notices what you add, change or take out while Ferry is sharing, so nobody has to start it again.
//!
//! It asks the folder instead of waiting to be told, because a network drive never tells.
use crate::{
    R,
    scan::{self, Changes, Look},
    shelf::{Shelf, Stamp},
    sign,
};
use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};

const OFTEN: Duration = Duration::from_secs(5);
/// Looking may take a hundredth of the time, however big the folder is or slow the disk.
const SHARE: u32 = 100;
/// The longest wait for a file that can't be read.
const LATER: Duration = Duration::from_secs(3600);
/// What was read and still doesn't match the shelf: how it was, when to try again, and how long to wait after that.
type Tried = HashMap<PathBuf, (Option<Stamp>, Instant, Duration)>;

/// Leave two thirds of the time for complete looks. Each clock pays for its own work, so even if both are
/// always busy, together they spend at most a hundredth of the time looking. Small shelves always fit a full look.
struct Next {
    full: Instant,
    folders: Instant,
}
impl Next {
    /// Charge the attempt to the clock that started it, including failures and recovery.
    fn attempt(
        &mut self,
        clock: impl Fn() -> Instant,
        look: impl FnOnce(bool) -> R<Changes>,
    ) -> (Duration, R<Changes>) {
        let start = clock();
        let full = start >= self.full;
        let seen =
            catch_unwind(AssertUnwindSafe(|| look(full))).unwrap_or_else(|_| Err("couldn't look at the folder".into()));
        (self.after(full, start, clock()), seen)
    }

    fn after(&mut self, full: bool, start: Instant, end: Instant) -> Duration {
        let took = end.duration_since(start);
        if full {
            self.full = end + took * (SHARE * 3 / 2);
        } else {
            self.folders = end + took * (SHARE * 3);
        }
        self.full.min(self.folders).saturating_duration_since(end).max(OFTEN)
    }
}

#[derive(Default)]
struct Observations {
    dirs: scan::Folders,
    last: Changes,
    consecutive: bool,
}
impl Observations {
    fn look(&mut self, shelf: &Shelf, full: bool) -> R<Changes> {
        // Keep paths as listing hints across errors and panics, never as evidence for settlement.
        let consecutive = std::mem::take(&mut self.consecutive);
        let now = self.dirs.changes(shelf, &self.last, full)?;
        let ready = if consecutive { settled(&self.last, &now) } else { Changes::new() };
        self.last = now;
        self.consecutive = true;
        Ok(ready)
    }
}

/// Looks for as long as it's `open`.
pub(crate) fn keep(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool) {
    let (mut wait, mut said, mut tried) = (OFTEN, String::new(), Tried::new());
    let mut looks = Observations::default();
    let now = Instant::now();
    let mut next = Next { full: now, folders: now };
    loop {
        sleep(wait);
        if !open() {
            return;
        }
        let (delay, seen) = next.attempt(Instant::now, |full| looks.look(shelf, full));
        wait = delay;
        let done = seen.and_then(|ready| {
            tried.retain(|path, (was, ..)| looks.last.get(path) == Some(was));
            due(&mut tried, ready, Instant::now, |some| scan::scan_only(shelf, Look::New, None, Some(some)).map(drop))?;
            sign::refresh(shelf, home) // somebody may have copied something into it too
        });
        // A drive that's unplugged is worth saying once, not every five seconds.
        let why = done.err().map_or(String::new(), |e: Box<dyn std::error::Error + Send + Sync>| e.to_string());
        if why != said && !why.is_empty() {
            eprintln!("ferry: {why}");
        }
        said = why;
    }
}

/// Reads what wasn't tried a moment ago, and doubles the wait each time, from when the last try was over. A file with a
/// bad spot never matches the shelf, and reading it all over again every few seconds is hard on a disk that's failing.
/// A look that went wrong as a whole doesn't count, because that says nothing about the files.
fn due(
    tried: &mut Tried,
    mut ready: Changes,
    clock: impl Fn() -> Instant,
    read: impl FnOnce(&Changes) -> R<()>,
) -> R<()> {
    let start = clock();
    ready.retain(|path, _| tried.get(path).is_none_or(|(_, next, _)| *next <= start));
    if ready.is_empty() {
        return Ok(());
    }
    read(&ready)?;
    let over = clock();
    for (path, is) in ready {
        let (_, next, wait) = tried.entry(path).or_insert((is, over, OFTEN * 2));
        (*next, *wait) = (over + *wait, (*wait * 2).min(LATER));
    }
    Ok(())
}
/// What's finished changing. A folder that's still being filled waits until two looks in a row see the same, so half a
/// chapter is never signed as a whole one.
pub(crate) fn settled(last: &Changes, now: &Changes) -> Changes {
    let moved = |a: &Changes, b: &Changes| -> HashSet<_> {
        a.iter()
            .filter(|(at, is)| b.get(*at) != Some(*is))
            .filter_map(|(at, _)| Some(at.parent()?.to_path_buf()))
            .collect()
    };
    let (new, old) = (moved(now, last), moved(last, now));
    let still = |at: &Path| at.parent().is_none_or(|dir| !new.contains(dir) && !old.contains(dir));
    now.iter().filter(|(at, _)| still(at)).map(|(at, is)| (at.clone(), *is)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::hash_map, option, prelude::*};
    use std::{cell::Cell, sync::LazyLock};

    #[test]
    fn complete_and_between_looks_pay_for_their_own_time() {
        let start = Instant::now();
        let mut next = Next { full: start, folders: start };
        let after = |ms| start + Duration::from_millis(ms);
        assert_eq!(next.after(true, start, after(1000)), OFTEN);
        assert_eq!(next.full, after(151000));
        assert_eq!(next.after(false, after(6000), after(6040)), Duration::from_secs(12));
        assert_eq!(next.after(false, after(18040), after(19040)), Duration::from_millis(131960));
        assert_eq!(next.after(true, after(151000), after(151010)), OFTEN);
        assert_eq!(next.folders, after(319040));
    }

    #[test]
    fn failed_looks_pay_only_on_their_own_clock() {
        let start = Instant::now();
        let mut next = Next { full: start, folders: start };
        let end = start + Duration::from_secs(2);
        next.after(true, start, end);
        let quick = end + OFTEN;
        let (wait, failed) = next.attempt(
            || quick,
            |full| {
                assert!(!full);
                Err("unplugged".into())
            },
        );
        assert_eq!(failed.unwrap_err().to_string(), "unplugged");
        assert_eq!(wait, OFTEN);
        assert_eq!(next.full, end + Duration::from_secs(300));
        let retry = quick + OFTEN;
        assert_eq!(next.after(false, retry, retry + Duration::from_secs(1)), Duration::from_secs(289));
        let full = next.full;
        assert_eq!(next.after(true, full, full + Duration::from_secs(2)), Duration::from_secs(9));
    }

    #[test]
    fn a_drive_gap_keeps_listing_hints_but_breaks_settlement() -> R<()> {
        use std::fs;
        let t = crate::entry::tests::Home::new("drive-gap");
        let root = t.0.join("books");
        let dir = root.join("series");
        let away = t.0.join("away");
        fs::create_dir_all(&dir)?;
        fs::create_dir(root.join("other"))?;
        let shelf = Shelf::open(&t.0.join("data"), &root)?;
        let mut looks = Observations::default();
        assert!(looks.look(&shelf, true)?.is_empty());
        let file = dir.join("new.cbz");
        fs::write(&file, [])?;
        looks.dirs.changed(&dir);
        assert!(looks.look(&shelf, false)?.is_empty());
        let first = looks.last.clone();
        assert!(first.contains_key(&file));
        fs::rename(&root, &away)?;
        assert!(looks.look(&shelf, false).is_err());
        fs::rename(&away, &root)?;
        assert!(looks.look(&shelf, false)?.is_empty());
        assert_eq!(looks.last, first);
        assert!(looks.dirs.listed <= 2, "leave the unchanged sibling alone");
        assert_eq!(looks.look(&shelf, false)?, first);
        Ok(())
    }

    fn some() -> impl Strategy<Value = Changes> {
        let stamp = option::of((0..3i64).prop_map(|size| Stamp { size, changed: 1, touched: 1, inode: 1 }));
        hash_map((0..3u8, 0..3u8).prop_map(|(dir, name)| PathBuf::from(format!("/{dir}/{name}"))), stamp, 0..9)
    }
    fn bad(size: i64) -> Changes {
        Changes::from([("/bad".into(), Some(Stamp { size, changed: 1, touched: 1, inode: 1 }))])
    }
    /// How often it's read between two times, looking every five seconds, if reading it takes `long`.
    fn times(tried: &mut Tried, is: &Changes, (from, to): (u64, u64), long: u64, goes: bool) -> usize {
        static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
        let (at, count) = (Cell::new(from), Cell::new(0));
        while at.get() < to {
            tried.retain(|path, (was, ..)| is.get(path) == Some(was));
            let read = |_: &Changes| {
                count.set(count.get() + 1);
                at.set(at.get() + long);
                if goes { Ok(()) } else { Err("the disk is full".into()) }
            };
            let done = due(tried, is.clone(), || *BEGAN + Duration::from_secs(at.get()), read);
            assert!(goes || done.is_err());
            at.set(at.get() + 5);
        }
        count.get()
    }
    #[test]
    fn a_file_that_cant_be_read_is_tried_less_and_less_often() {
        let (mut tried, day) = (Tried::new(), 86_400);
        let mut times = |is: &Changes, from, to| times(&mut tried, is, (from, to), 0, true);
        assert_eq!(times(&bad(1), 0, 60), 3);
        assert_eq!(times(&bad(1), 60, 3600), 6);
        assert_eq!(times(&bad(1), day, 2 * day), 24, "never given up on");
        assert_eq!(times(&bad(2), 2 * day, 2 * day + 5), 1, "somebody changed it, so it's tried at once");
        assert_eq!(times(&Changes::new(), 3 * day, 3 * day + 5), 0);
        assert_eq!(times(&bad(2), 3 * day + 5, 3 * day + 10), 1, "it was fine in between");
    }
    /// Each try takes 100 seconds, so they start at 0, 110, 230, 370 and 550.
    #[test]
    fn a_slow_disk_rests_between_two_tries() {
        assert_eq!(times(&mut Tried::new(), &bad(1), (0, 600), 100, true), 5);
    }
    #[test]
    fn a_look_that_goes_wrong_makes_no_file_wait() {
        let mut tried = Tried::new();
        assert_eq!(times(&mut tried, &bad(1), (0, 60), 0, false), 12);
        assert!(tried.is_empty());
    }
    proptest! {
        /// Whatever happens between two looks, a folder is taken whole and only if nothing in it moved.
        #[test]
        fn half_a_folder_is_never_taken(last in some(), now in some()) {
            let ready = settled(&last, &now);
            for dir in ["/0", "/1", "/2"] {
                let of = |all: &Changes| all.iter().filter(|(at, _)| at.starts_with(dir)).map(|(at, is)| (at.clone(), *is)).collect::<Changes>();
                let want = if of(&last) == of(&now) { of(&now) } else { Changes::new() };
                prop_assert_eq!(of(&ready), want);
            }
        }
    }
}
