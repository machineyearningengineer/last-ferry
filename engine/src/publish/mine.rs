//! The chapters of a series: which are yours to publish, what would be signed with each, and what the series is called.
use super::{State, choice::Out, key, profile, words};
use crate::{
    R,
    action::Asked,
    answers::unhex,
    shelf::{Series, Shelf, Work},
};
use ferry_core::{
    PublicKey,
    format::{Item, Release},
    list,
};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// A chapter in the review.
pub(super) struct Row {
    pub(super) work: Work,
    /// Where its file is, which stays the same when it's edited.
    pub(super) place: String,
    /// Nothing if it can be published.
    pub(super) why: Option<String>,
    pub(super) out: Option<(Out, Release)>,
    /// Every word that's signed with it.
    pub(super) says: Map<String, Value>,
    pub(super) state: &'static str,
}

/// Why a chapter isn't yours to publish.
fn refused(shelf: &Shelf, series: &Series, work: &Work, by: PublicKey) -> R<Option<String>> {
    let me = by.to_string();
    let called = |key: &str| -> R<String> {
        Ok(profile::heard(shelf, key)?.map_or("somebody else".into(), |name| format!("“{name}”")))
    };
    if !work.here() {
        return Ok(Some("Its pages aren’t on this device".into()));
    }
    let pages = match work.same() {
        Some(same) => same,
        None => return Ok(Some("Ferry couldn’t sign it. Check its file".into())),
    };
    if let Some(server) = shelf.pages_from(series, &pages)? {
        let name = server.split_once(' ').map_or("a server", |(_, name)| name);
        return Ok(Some(format!("It came from {name}, an online server. You can only publish your own comics")));
    }
    let (signer, was) = work.signers();
    Ok(match signer {
        None => Some("Ferry couldn’t sign it. Check its file".into()),
        Some(signer) if signer != me => {
            Some(format!("It was published by {}. Only they can publish it", called(signer)?))
        }
        _ if !was.is_empty() && was != me => {
            Some(format!("It was changed from a chapter by {}, so it isn’t yours to publish", called(was)?))
        }
        _ => match shelf.mostly_by(work, &me)? {
            Some(other) => Some(format!("It has the same pages as a chapter by {}", called(&other)?)),
            None => None,
        },
    })
}

pub(super) fn people(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for one in text.split(',').filter_map(|one| profile::line(one, 100)) {
        if !all.contains(&one) {
            all.push(one);
        }
    }
    all.truncate(20);
    all
}

/// Every chapter of a series, with what would be signed.
pub(super) fn chapters(
    shelf: &Shelf,
    series: &Series,
    by: PublicKey,
    lang: Option<&String>,
    people: Option<&Vec<String>>,
) -> R<Vec<Row>> {
    let mut rows = vec![];
    for work in shelf.all_in(series)? {
        let mut why = refused(shelf, series, &work, by)?;
        let raw = work.release.filter(|_| why.is_none()).map(|print| shelf.release(&print)).transpose()?.flatten();
        let (mut out, mut says) = (None, Map::new());
        if let (Some(raw), Some(print)) = (raw, work.release) {
            let release: Release = list::open(&raw, by)?;
            let title = Some(work.title.clone());
            let item = Item { from: by, release: print, title, series: None, label: None, date: None, docks: None };
            says = words::says(&release, lang, people)?;
            out = Some((Out::new(item, &release), release));
        } else if why.is_none() {
            why = Some("Ferry couldn’t sign it. Check its file".into());
        }
        let place = format!("{} {}", shelf.folder(), shelf.spot_of(work.id)?);
        rows.push(Row { work, place, why, out, says, state: "refused" });
    }
    Ok(rows)
}
/// What to call it: what you typed, or what it was called there before, even if its folder was renamed since.
pub(super) fn title(a: &Asked, shelf: &Shelf, state: &State, series: &Series, rows: &[Row]) -> R<(String, bool)> {
    let key = key(shelf, series);
    let out = |old: &&Out| rows.iter().any(|row| row.out.as_ref().is_some_and(|(new, _)| old.is(new)));
    let was: BTreeSet<&String> = state.all.iter().filter(out).filter_map(|old| old.item.series.as_ref()).collect();
    let known = state.titles.get(&key).or(was.first().copied());
    let title = match a.text("title") {
        Some(title) => profile::line(title, 200).ok_or("Give it a title")?,
        None => known.cloned().unwrap_or_else(|| series.display().to_string()),
    };
    for (other, _) in state.titles.iter().filter(|(other, called)| **other != key && **called == title) {
        // One whose folder was renamed has the same chapters, and there's nothing where it was.
        let gone = match other.split_once(' ') {
            Some((folder, place)) if folder == shelf.folder() => {
                unhex(place).is_none_or(|place| shelf.series_at(&place).is_ok_and(|series| series.is_none()))
            }
            _ => true,
        };
        if !(gone && was.contains(&title)) {
            return Err(format!("You’ve published another comic called “{title}”. Give this one another title").into());
        }
    }
    Ok((title, known.is_none()))
}
