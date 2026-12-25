//! Looks after a shelf while it's open. Some of it is read again every day, so all of it is about once a month. What
//! went bad is mended from this disk, or by somebody whose shelf listed it.
use crate::{
    R,
    answers::now,
    coming,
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
    for job in [keep, watch::keep].into_iter().take(if app { 1 } else { 2 }) {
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
        let round = || read(shelf, home, open).and_then(|()| mend(shelf, home));
        if let Ok(Err(e)) = catch_unwind(AssertUnwindSafe(round)) {
            eprintln!("ferry: {e}");
        }
        wait = OFTEN;
    }
}

/// Reads today's part, from where the last one stopped.
fn read(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool) -> R<()> {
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
    let part = (shelf.total()?.bytes / ROUND).max(LEAST);
    let mut done = 0;
    while done < part {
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
        at = id;
        if coming::is_list(&path) {
            continue;
        }
        // Written down first, so a file that stops us is passed over next time.
        shelf.set("round", &format!("{day} {at} {began}"))?;
        let start = Instant::now();
        scan::again(shelf, &path, stamp)?;
        done += stamp.size as u64;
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
