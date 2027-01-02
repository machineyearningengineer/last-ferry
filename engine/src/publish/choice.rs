//! Which chapters go public. One does only if the review you said yes to showed it switched on, and only this file decides.
//!
//! It doesn't matter how you got there: the first time, after a try that failed, once it was edited, renamed or made private,
//! or into another folder. Each of them makes a review, and each review asks [`state`] about every chapter.
use super::Row;
use crate::{R, shelf::Shelf};
use ferry_core::{
    Print, PublicKey,
    format::{Item, Release},
    list,
    verdict::line,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One chapter that's been published.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Out {
    pub(super) item: Item,
    pub(super) line: Print,
    pub(super) number: u64,
    /// What its pages are, together.
    pub(super) same: Print,
}
impl Out {
    pub(super) fn new(item: Item, release: &Release) -> Out {
        let ((_, line), (number, _)) = line(release, item.release);
        Out { item, line, number, same: crate::shelf::same(release.files.iter().map(|f| f.print)) }
    }
    /// Whether they're one chapter, or the same pages signed again with a newer key.
    pub(super) fn is(&self, other: &Out) -> bool {
        self.line == other.line || self.same == other.same
    }
}

/// A chapter you left out. Any one of these is enough to know it by: signing it again changes its line, editing it changes its
/// pages, and renaming it changes its place.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Left {
    pub(super) place: String,
    pub(super) line: Print,
    pub(super) same: Print,
}
impl Left {
    fn is(&self, place: &str, new: &Out) -> bool {
        self.place == place || self.line == new.line || self.same == new.same
    }
}
/// Whether you left this chapter out: just now, or the last time if you haven't said.
pub(super) fn off(said: Option<&BTreeSet<Print>>, kept: &[Left], place: &str, new: &Out) -> bool {
    let mut kept = kept.iter().filter(|left| left.is(place, new));
    match said {
        None => kept.next().is_some(),
        // It may have been edited or signed again since you said so, and then what was kept still knows which one you meant.
        Some(said) => {
            let names = |line, same| said.contains(line) || said.contains(same);
            names(&new.line, &new.same) || kept.any(|left| names(&left.line, &left.same))
        }
    }
}
/// What a review says about a chapter of yours, given what's listed in that folder already. It's the whole rule: `new` and
/// `changed` are switched on and go public, and `left` doesn't. `published` is public as it is.
pub(super) fn state(new: &Out, listed: &[Out], off: bool) -> &'static str {
    match listed.iter().find(|old| old.is(new)) {
        Some(old) if old.item.release == new.item.release => "published",
        Some(old) if old.line == new.line && old.number > new.number => "published",
        _ if off => "left",
        Some(_) => "changed",
        None => "new",
    }
}
/// Remembers what was off, and forgets what was on, for every chapter that had a switch.
pub(super) fn remember(kept: &mut Vec<Left>, rows: &[Row]) {
    let switched = || rows.iter().filter_map(|row| Some((row, &row.out.as_ref()?.0)));
    for (row, new) in switched().filter(|(row, _)| matches!(row.state, "new" | "changed")) {
        kept.retain(|left| !left.is(&row.place, new));
    }
    for (row, new) in switched().filter(|(row, _)| row.state == "left") {
        kept.retain(|left| left.place != row.place);
        kept.push(Left { place: row.place.clone(), line: new.line, same: new.same });
    }
}
/// What you saw and said yes to, as it is once it's signed again. A chapter that arrived since then waits for the next look,
/// and if one of these says something else now, nothing goes.
pub(super) fn agreed(saw: &[Row], now: Vec<Row>) -> R<Vec<Out>> {
    let on = saw.iter().filter(|row| row.state != "left");
    let yes: BTreeMap<Print, &Row> = on.filter_map(|row| Some((row.out.as_ref()?.0.same, row))).collect();
    let mut all = vec![];
    for row in now {
        let Some((new, _)) = row.out else { continue };
        let Some(was) = yes.get(&new.same) else { continue };
        if was.says != row.says {
            return Err("Something changed since you looked. Look again before you publish".into());
        }
        all.push(new);
    }
    Ok(all)
}
/// Puts a chapter where the one it replaces was, or after the last of its series.
pub(super) fn join(all: &mut Vec<Out>, out: Out) {
    if all.iter().any(|old| old.line == out.line && old.number > out.number) {
        return;
    }
    let spot = all.iter().position(|old| old.is(&out));
    // All of a series goes by the title it has now.
    let was = spot.and_then(|n| all.get(n)).and_then(|old| old.item.series.clone());
    if was.is_some() && was != out.item.series {
        for old in all.iter_mut().filter(|old| old.item.series == was) {
            old.item.series.clone_from(&out.item.series);
        }
    }
    all.retain(|old| !old.is(&out));
    let after = || all.iter().rposition(|old| old.item.series == out.item.series).map(|n| n + 1);
    let spot = spot.or_else(after).unwrap_or(all.len()).min(all.len());
    all.insert(spot, out);
}

/// What's published already and isn't in this folder, so it would go there too, and then what stays behind because it's private
/// now. What's in `rows` has a switch of its own.
pub(super) fn carried(
    shelf: &Shelf,
    (all, titles): (&[Out], &BTreeMap<String, String>),
    listed: &[Out],
    rows: &[Row],
    by: PublicKey,
) -> R<(Vec<Out>, Vec<Out>)> {
    let there = |one: &Out| listed.iter().any(|old| old.is(one) && (old.line != one.line || old.number >= one.number));
    let here = |one: &Out| rows.iter().any(|row| row.out.as_ref().is_some_and(|(new, _)| new.is(one)));
    let some: Vec<Out> = all.iter().filter(|one| !there(one) && !here(one)).cloned().collect();
    if some.is_empty() {
        return Ok((some, vec![]));
    }
    // One may have been edited or renamed since, or its file may be gone, so it's known by its pages, its line and its title.
    let (mut hidden, mut names) = (BTreeSet::new(), BTreeSet::new());
    for series in shelf.private()? {
        let key = super::key(shelf, &series);
        names.insert(titles.get(&key).cloned().unwrap_or_else(|| series.display().to_string()));
        for work in shelf.all_in(&series)? {
            hidden.extend(work.same());
            if let Some(print) = work.release.filter(|_| work.signers().0 == Some(&by.to_string()))
                && let Some(raw) = shelf.release(&print)?
            {
                hidden.insert(line(&list::open(&raw, by)?, print).0.1);
            }
        }
    }
    let private = |one: &Out| hidden.contains(&one.same) || hidden.contains(&one.line);
    names.extend(some.iter().filter(|one| private(one)).filter_map(|one| one.item.series.clone()));
    let named = |one: &Out| one.item.series.as_ref().is_some_and(|series| names.contains(series));
    Ok(some.into_iter().partition(|one| !private(one) && !named(one)))
}
