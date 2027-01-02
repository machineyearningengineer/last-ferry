//! What you opened. It comes before whatever is on its way by itself, and the last one you opened comes first.
use super::{Note, all, gone, place};
use crate::{R, answers::unhex, disk, shelf::Shelf};
use ferry_core::Print;
use std::{collections::HashSet, fs, io::Write, path::Path};

/// One line for each chapter somebody opened, in the order that happened. It's only about who goes first, so it doesn't
/// matter if it's lost.
const OPENED: &str = "opened";
const MOST: u64 = 1 << 20;

/// Puts these before everything else. The last of them comes first.
pub(super) fn first(root: &Path, some: impl Iterator<Item = Print>) -> R<()> {
    let (at, lines) = (place(root).join(OPENED), some.map(|p| format!("{p}\n")).collect::<String>());
    if lines.is_empty() || !place(root).is_dir() {
        return Ok(());
    }
    let long = fs::metadata(&at).is_ok_and(|m| m.len() + lines.len() as u64 > MOST);
    let mut file = fs::OpenOptions::new().create(true).append(!long).write(long).truncate(long).open(at)?;
    Ok(file.write_all(lines.as_bytes())?)
}
/// What you opened, the last one first.
pub(crate) fn opened(root: &Path) -> Vec<Print> {
    let raw = disk::short(&place(root).join(OPENED), MOST).unwrap_or_default();
    let mut seen = HashSet::new();
    let lines = String::from_utf8_lossy(&raw);
    lines.lines().rev().filter_map(Print::read).filter(|p| seen.insert(*p)).collect()
}
pub(super) fn tidy(root: &Path) {
    let _ = fs::remove_file(place(root).join(OPENED));
}

/// One chapter and `ahead` more after it, or a whole series, as far as they aren't here.
fn away(shelf: &Shelf, id: &str, ahead: Option<u64>) -> R<Vec<Note>> {
    let mut some = vec![];
    if let Some(mut work) = Print::read(id).map(|p| shelf.work_of(&p)).transpose()?.flatten() {
        some.extend(work.release);
        for _ in 0..ahead.unwrap_or(0).min(20) {
            let Some((next, _)) = shelf.beside(&work)?.1 else { break };
            some.extend(next.release);
            work = next;
        }
    } else if let Some(series) = unhex(id).map(|at| shelf.series_at(&at)).transpose()?.flatten() {
        some = shelf.asleep_in(&series)?;
    }
    Ok(some.iter().filter_map(|p| Note::open(&shelf.root, *p)).collect())
}
pub(crate) fn opens(n: &Note, root: &Path) -> bool {
    n.list(root).is_ok_and(|(_, list)| list.files.iter().all(|p| p.kind.picture().is_some()))
}
/// How many chapters `wake` would fetch that hold files nobody here can open.
pub(crate) fn unknown(shelf: &Shelf, id: &str) -> R<usize> {
    Ok(away(shelf, id, None)?.iter().filter(|n| n.asleep && !opens(n, &shelf.root)).count())
}
/// Wakes one chapter and `ahead` more after it, or a whole series, and puts those before everything else. Says how many were
/// asleep. With `ahead`, somebody only opened it to read. That isn't a yes to files nobody here can open, so a chapter with
/// one of those sleeps on.
pub(crate) fn wake(shelf: &Shelf, id: &str, ahead: Option<u64>) -> R<usize> {
    let (root, mut notes) = (&shelf.root, away(shelf, id, ahead)?);
    notes.retain(|n| !n.asleep || ahead.is_none() || opens(n, root));
    for n in notes.iter().filter(|n| n.asleep || !n.paused(root)) {
        n.asked_for(root)?;
        n.wake(shelf)?;
        if n.asleep && n.release.to_string() == id && n.reading(root).is_none() {
            n.read_to(root, 0)?; // somebody has it open, so it comes before anything else
        }
    }
    first(root, notes.iter().rev().map(|n| n.release))?;
    Ok(notes.iter().filter(|n| n.asleep).count())
}
/// Carries on with one chapter or series you chose, before the rest.
pub(super) fn chosen(shelf: &Shelf, id: &str) -> R<()> {
    let notes = all(shelf)?;
    first(&shelf.root, notes.iter().rev().filter(|n| n.is(id)).map(|n| n.release))
}
/// Nobody wants its pages any more, only its list. Somebody may open it at the same moment, and then it comes.
pub(crate) fn rest(shelf: &Shelf, release: &Print) -> R<()> {
    let dir = place(&shelf.root).join(release.to_string());
    gone(fs::rename(dir.join(super::ITSELF), dir.join(super::ASLEEP)))?;
    shelf.sleep(release)?;
    if dir.is_dir() && !dir.join(super::ASLEEP).exists() { shelf.wake(release) } else { Ok(()) }
}
