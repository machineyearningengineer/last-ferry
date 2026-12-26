//! A backup made by Mihon, or by one of the apps that grew from Tachiyomi. It's a protobuf, and this reads the few fields that
//! say what you read. The numbers are theirs, from `data/backup/models` in their source.
use super::row::{Found, Row, day};
use crate::{R, entry::link};
use ferry_core::Print;
use std::collections::BTreeSet;

/// One field: its number, and what's in it.
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    /// Four bytes, which is how a chapter's number is written.
    Small([u8; 4]),
    Large,
}
struct Fields<'a>(&'a [u8]);
impl<'a> Fields<'a> {
    fn number(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let (byte, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= u64::from(byte & 127) << shift;
            if byte & 128 == 0 {
                return Some(n);
            }
        }
        None
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (one, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(one)
    }
    fn field(&mut self) -> Option<(u64, Field<'a>)> {
        let key = self.number()?;
        let field = match key & 7 {
            0 => Field::Number(self.number()?),
            1 => self.take(8).map(|_| Field::Large)?,
            2 => {
                let long = usize::try_from(self.number()?).ok()?;
                Field::Bytes(self.take(long)?)
            }
            5 => Field::Small(self.take(4)?.try_into().ok()?),
            _ => return None,
        };
        Some((key >> 3, field))
    }
}
/// One at a time, so a big one takes no more room than it has already. Ends with nothing if it's cut short, or isn't one of these.
impl<'a> Iterator for Fields<'a> {
    type Item = Option<(u64, Field<'a>)>;
    fn next(&mut self) -> Option<Self::Item> {
        let one = (!self.0.is_empty()).then(|| self.field())?;
        if one.is_none() {
            self.0 = &[];
        }
        Some(one)
    }
}
fn text(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).trim().into()
}

/// A place that Mihon can tell how far you are, and the link that makes.
fn site(which: u64, id: u64) -> Option<String> {
    let place = match which {
        1 => "mal/manga",
        2 => "anilist",
        3 => "kitsu/manga",
        4 => "shikimori/manga",
        5 => "bangumi",
        7 => "mangaupdates",
        _ => return None, // your own servers, and ones that are too new to know
    };
    (id > 0).then(|| format!("{place}:{id}"))
}
/// Each site counts these its own way.
fn status(which: u64, says: u64) -> &'static str {
    let all: &[&str] = match which {
        1 => &["", "reading", "finished", "paused", "dropped", "", "want", "reading"],
        2 | 4 => &["", "reading", "finished", "paused", "dropped", "want", "reading"],
        3 => &["", "reading", "finished", "paused", "dropped", "want"],
        5 => &["", "want", "finished", "reading", "paused", "dropped"],
        7 => &["reading", "want", "finished", "dropped", "paused"],
        _ => &[],
    };
    usize::try_from(says).ok().and_then(|n| all.get(n)).copied().unwrap_or("")
}

/// Where it's from, and what it's called there. A folder on the phone can be called anything, so one that no link could say goes
/// by its fingerprint.
fn own(source: i64, url: &str) -> String {
    let whole = format!("mihon/{source}:{url}");
    link(&whole)
        .ok()
        .filter(|link| *link == whole)
        .unwrap_or_else(|| format!("mihon/{source}:{}", Print::of(url.as_bytes())))
}
/// No chapter has a number like this.
const MOST: f32 = 1e6;

#[derive(Default)]
struct Track {
    which: u64,
    id: u64,
    upto: f32,
    score: f32,
    status: u64,
    began: i64,
    ended: i64,
}
impl Track {
    fn read(raw: &[u8]) -> Option<Track> {
        let mut one = Track::default();
        for field in Fields(raw) {
            match field? {
                (1, Field::Number(n)) => one.which = n,
                // Old backups have it in another field.
                (3 | 100, Field::Number(n)) if n > 0 => one.id = n,
                (6, Field::Small(raw)) => one.upto = f32::from_le_bytes(raw),
                (8, Field::Small(raw)) => one.score = f32::from_le_bytes(raw),
                (9, Field::Number(n)) => one.status = n,
                (10, Field::Number(n)) => one.began = n.cast_signed(),
                (11, Field::Number(n)) => one.ended = n.cast_signed(),
                _ => {}
            }
        }
        Some(one)
    }
}
/// The number of a chapter you finished. One that Mihon couldn't work out is below 0.
fn chapter(raw: &[u8]) -> Option<(bool, f32)> {
    let (mut read, mut number) = (false, 0.0);
    for field in Fields(raw) {
        match field? {
            (4, Field::Number(n)) => read = n != 0,
            (9, Field::Small(raw)) => number = f32::from_le_bytes(raw),
            _ => {}
        }
    }
    Some((read, number))
}

#[derive(Default)]
struct Manga {
    row: Row,
    /// In the library, and not only opened once.
    kept: bool,
}
fn manga(raw: &[u8]) -> Option<Manga> {
    let (mut source, mut url, mut one) = (0i64, String::new(), Manga { kept: true, ..Manga::default() });
    let (mut upto, mut any, mut tracks) = (-1f32, false, vec![]);
    for field in Fields(raw) {
        match field? {
            (1, Field::Number(n)) => source = n.cast_signed(),
            (2, Field::Bytes(raw)) => url = text(raw),
            (3, Field::Bytes(raw)) => one.row.title = text(raw),
            (16, Field::Bytes(raw)) => {
                let (read, number) = chapter(raw)?;
                any |= read;
                // Some sources number them by the date, and that isn't how far you are.
                upto = if read && number < MOST { upto.max(number) } else { upto };
            }
            // There are six sites it could be.
            (18, Field::Bytes(raw)) if tracks.len() < 32 => tracks.push(Track::read(raw)?),
            (100, Field::Number(n)) => one.kept = n != 0,
            (110, Field::Bytes(raw)) => one.row.noted = !text(raw).is_empty(),
            _ => {}
        }
    }
    let (mut links, mut states) = (vec![], BTreeSet::new());
    for track in &tracks {
        let Some(link) = site(track.which, track.id) else { continue };
        links.push((track.which != 2, link));
        upto = if track.upto < MOST { upto.max(track.upto) } else { upto };
        if track.score > 0.0 && track.score <= 100.0 && one.row.score.is_empty() {
            one.row.scored = true;
            one.row.score = format!("Mihon {}", track.score);
        }
        let state = status(track.which, track.status);
        states.insert((super::row::rank(state), state));
        for (to, from) in [(&mut one.row.began, track.began), (&mut one.row.ended, track.ended)] {
            if to.is_empty() {
                // Midnight where you were, which is another day in most of the world, up to 13 hours from here. Kitsu says the very moment.
                let half = if track.which == 3 || from == 0 { 0 } else { 13 * 3_600_000 };
                *to = day(from.saturating_add(half));
            }
        }
    }
    // AniList knows the other one too, so its number is the one most lists agree on.
    links.sort();
    one.row.links = links.into_iter().map(|(_, link)| link).collect();
    if !url.is_empty() {
        one.row.links.push(own(source, &url));
    }
    one.row.kind = "comic".into();
    one.row.upto = if upto > 0.0 { format!("{:.3}", upto) } else { String::new() };
    let state = states.last().map(|(_, state)| *state).filter(|state| !state.is_empty()).unwrap_or(match any {
        true => "reading",
        false => "want",
    });
    one.row.state = state.into();
    Some(one)
}
/// Everything in a backup. Not one of theirs, if it doesn't read as one from start to end.
pub(super) fn read(raw: &[u8]) -> R<Option<Found>> {
    let mut found = Found { from: "Mihon".into(), ..Found::default() };
    for field in Fields(raw) {
        let Some(field) = field else { return Ok(None) };
        let (1, Field::Bytes(raw)) = field else { continue };
        let Some(one) = manga(raw) else { return Ok(None) };
        // Something you only looked at once isn't something you read.
        if !one.kept && one.row.state == "want" {
            continue;
        }
        found.push(one.row)?;
    }
    Ok(Some(found).filter(|found| !found.rows.is_empty()))
}
