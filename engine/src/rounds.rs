//! Looks after a shelf while it's open. Some of it is read again every day, so all of it is about once a month. What
//! went bad is mended from this disk, or by somebody whose shelf listed it.
use crate::{
    R,
    answers::now,
    coming, community,
    copy::{KEEP, busy, sweep, turn},
    repair, scan,
    shelf::{Shelf, own::clear_old},
    watch,
};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::Weak,
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

const DAY: u64 = 86_400;
/// How many days it takes to read everything once.
const ROUND: u64 = 30;
/// A small shelf is read whole every day, because it takes no time.
const LEAST: u64 = 64_000_000;
/// Opening comes first.
const SOON: Duration = Duration::from_secs(5);
const OFTEN: Duration = Duration::from_secs(600);

/// Starts looking after it, for as long as `open` has somebody holding it. An app looks for new files itself, whenever it
/// comes to the front.
pub(crate) fn start<T: Send + Sync + 'static>(shelf: &Shelf, home: &Path, app: bool, open: &Weak<T>) {
    for job in [keep, community::keep, watch::keep].into_iter().take(if app { 2 } else { 3 }) {
        let (home, open) = (home.to_path_buf(), open.clone());
        match shelf.again(&home) {
            Ok(shelf) => drop(spawn(move || job(&shelf, &home, &|| open.strong_count() > 0))),
            Err(e) => eprintln!("ferry: {e}"),
        }
    }
}
fn keep(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool) {
    let mut wait = SOON;
    loop {
        sleep(wait);
        if !open() {
            return;
        }
        if let Ok(Err(e)) = catch_unwind(AssertUnwindSafe(|| round(shelf, home, open))) {
            eprintln!("ferry: {e}");
        }
        wait = OFTEN;
    }
}

fn round(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool) -> R<()> {
    // With its drive away, today's part would go by without being read. `watch` says that it's away.
    if scan::plugged(shelf).is_err() {
        return Ok(());
    }
    read(shelf, home, open, LEAST)?;
    mend(shelf, home)
}
/// Reads today's part, from where the last one stopped.
fn read(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool, least: u64) -> R<()> {
    // An app may still be reading everything for the first time.
    if !shelf.looked()? {
        return Ok(());
    }
    let today = now() / DAY;
    let kept = shelf.own("round")?.unwrap_or_default();
    let mut kept = kept.split(' ').map(|n| n.parse().unwrap_or(0));
    let mut next = || kept.next().unwrap_or(0);
    let (day, mut at, mut began) = (next(), next(), next());
    if day == today {
        return Ok(());
    }
    if at == 0 {
        began = now();
    }
    // A new shelf and a clock that went backwards both get a normal first day.
    let days = if day == 0 { 1 } else { today.saturating_sub(day).clamp(1, ROUND) };
    let part = shelf.total()?.bytes.div_ceil(ROUND).max(least).saturating_mul(days);
    let mut done = 0u64;
    loop {
        if !open() {
            return Ok(());
        }
        let Some((id, path, stamp)) = shelf.after(at)? else {
            // Everything has been read since this round began.
            let last = shelf.own("checked")?.and_then(|at| at.parse().ok()).unwrap_or(0);
            shelf.set("checked", &began.max(last).to_string())?;
            at = 0;
            break;
        };
        // Look for the end first, so a round that fits its budget exactly counts today.
        // A month away warrants the whole remainder. Archives can exceed their indexed page bytes.
        if days < ROUND && done >= part {
            break;
        }
        at = id;
        if coming::is_list(&path) {
            continue;
        }
        // Written down first, so a file that stops us is passed over next time.
        shelf.set("round", &format!("{day} {at} {began}"))?;
        let start = Instant::now();
        scan::again(shelf, &path, stamp)?;
        done = done.saturating_add(stamp.size as u64);
        // Half the time belongs to whoever is reading.
        sleep(start.elapsed());
    }
    shelf.set("round", &format!("{today} {at} {began}"))?;
    clear_old(home)
}

/// Tries once a day, because whoever has the page may not be there today.
fn mend(shelf: &Shelf, home: &Path) -> R<()> {
    let today = (now() / DAY).to_string();
    if shelf.hurts()?.is_empty() || shelf.own("mended")?.as_ref() == Some(&today) {
        return Ok(());
    }
    // Kept until the end, so nothing is copied into this folder meanwhile.
    let turn = turn(home, &shelf.root)?;
    if busy(&turn) {
        return Ok(());
    }
    sweep(&shelf.root);
    shelf.set("mended", &today)?;
    let done = repair::repair(shelf, home, None, KEEP, repair::Care::LoseNothing, &|_| {})?;
    // The rest is as it was. For these, somebody may have to find the comic.
    for (file, why) in done.left.iter().filter(|(file, _)| done.unsure.contains(file)) {
        eprintln!("ferry: {} may have been replaced. {why}", file.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;
    use std::fs;

    #[test]
    fn todays_part_waits_for_a_drive_thats_away() {
        let base = std::env::temp_dir().join(format!("ferry-rounds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, root, away) = (base.join("home"), base.join("shelf"), base.join("away"));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("One.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0").unwrap();
        let shelf = Shelf::open(&home, &root).unwrap();
        scan::scan(&shelf, scan::Look::New, None).unwrap();
        let read = || {
            round(&shelf, &home, &|| true).unwrap();
            shelf.own("round").unwrap().is_some()
        };
        fs::rename(&root, &away).unwrap();
        assert!(!read(), "it's gone");
        fs::create_dir(&root).unwrap();
        assert!(!read(), "only an empty folder is left");
        fs::remove_dir(&root).unwrap();
        fs::rename(&away, &root).unwrap();
        assert!(read(), "it's back");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn reopening_catches_up_at_most_one_round_from_the_saved_cursor() -> R<()> {
        let base = crate::entry::tests::Home::new("weekly-check");
        let (home, root) = (base.0.join("home"), base.0.join("comics"));
        for i in 0..30u8 {
            let mut page = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0".to_vec();
            page.push(i);
            fs::write(root.join(format!("{i}.png")), page)?;
        }
        let shelf = Shelf::open(&home, &root)?;
        scan::scan(&shelf, scan::Look::New, None)?;
        let today = now() / DAY;
        shelf.set("round", &format!("{} 0 0", today - 7))?;
        drop(shelf);
        let shelf = Shelf::open(&home, &root)?;
        // Scale the daily minimum down for this tiny fixture.
        read(&shelf, &home, &|| true, 1)?;
        let saved = shelf.own("round")?.unwrap();
        assert_eq!(saved.split_whitespace().nth(1), Some("7"));
        read(&shelf, &home, &|| true, 1)?;
        assert_eq!(shelf.own("round")?.as_ref(), Some(&saved));
        assert!(shelf.own("checked")?.is_none());
        let began = saved.split_whitespace().nth(2).unwrap();
        for (age, cursor, expected) in [(6, 7, "13"), (7, 23, "0")] {
            shelf.set("round", &format!("{} {cursor} {began}", today - age))?;
            read(&shelf, &home, &|| true, 1)?;
            let kept = shelf.own("round")?.unwrap();
            assert_eq!(kept.split_whitespace().nth(1), Some(expected));
        }
        assert_eq!(shelf.own("checked")?.as_deref(), Some(began));
        for (age, cursor) in [(30, 0), (90, 7)] {
            shelf.set("round", &format!("{} {cursor} {began}", today - age))?;
            let visited = std::cell::RefCell::new(Vec::new());
            let open = || {
                let kept = shelf.own("round").unwrap().unwrap();
                visited.borrow_mut().push(kept.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap());
                true
            };
            read(&shelf, &home, &open, 1)?;
            assert_eq!(*visited.borrow(), (cursor..=30).collect::<Vec<_>>());
            assert_eq!(shelf.own("round")?.unwrap().split_whitespace().nth(1), Some("0"));
            read(&shelf, &home, &open, 1)?;
            assert_eq!(*visited.borrow(), (cursor..=30).collect::<Vec<_>>());
        }
        for previous in [0, today + 1] {
            shelf.set("round", &format!("{previous} 0 0"))?;
            read(&shelf, &home, &|| true, 1)?;
            let kept = shelf.own("round")?.unwrap();
            assert_eq!(kept.split_whitespace().nth(1), Some("1"));
        }
        Ok(())
    }
}
