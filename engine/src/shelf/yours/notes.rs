//! What you wrote, highlighted or drew on a page. It's kept apart from the comic, which never changes.
//!
//! Each one is a `jot` about the chapter. Its spot is a number picked at random, and its value is the page, where its words
//! are and how many parts they're in. The words are too long for one fact, so they're in `jotted` facts, which are written once
//! and never changed. Two devices that write at the same time each write their own parts, and the latest `jot` says which count.
use super::{Fact, R, Row, Shelf, WORK, Work, params};
use crate::answers::{hex, unhex};
use ferry_core::Print;

pub(crate) const JOT: &str = "jot";
pub(crate) const JOTTED: &str = "jotted";
pub(in crate::shelf) const INDEX: &str = "create index if not exists yours.fact_jot on fact(at, about, spot)
    where what = 'jot' and value <> ''";
/// Parts of one thing are beside each other, from a number that ends in this many zeros.
const PARTS: i64 = 1 << 8;
/// A fact holds 500 bytes.
const PART: usize = 480;

/// One thing you kept on a page, as it was written.
pub(crate) struct Note {
    pub(crate) id: i64,
    pub(crate) page: u32,
    pub(crate) body: String,
    pub(crate) at: i64,
}
/// The same, and where to open it.
pub(crate) struct Found {
    pub(crate) work: Work,
    pub(crate) print: Print,
    pub(crate) note: Note,
    pub(crate) cursor: String,
}

/// The page, where the parts begin and how many there are.
fn head(value: &str) -> Option<(u32, i64, i64)> {
    let mut all = value.split(' ');
    let (page, first, parts) = (all.next()?.parse().ok()?, all.next()?.parse().ok()?, all.next()?.parse().ok()?);
    let sound = page > 0 && first > 0 && first % PARTS == 0 && (1..=PARTS).contains(&parts) && all.next().is_none();
    sound.then_some((page, first, parts))
}
/// Whether a fact is one this could have written.
pub(super) fn sound(what: &str, spot: i64, value: &str) -> bool {
    spot > 0 && (what == JOTTED || value.is_empty() || head(value).is_some())
}
/// A program that keeps numbers as fractions can still say this one exactly.
fn fresh() -> R<i64> {
    let any = getrandom::u64().map_err(|_| "couldn't make a number for this note")? >> 12;
    Ok((i64::try_from(any)? & !(PARTS - 1)).max(PARTS))
}
fn pieces(body: &str) -> Vec<&str> {
    let (mut rest, mut out) = (body, vec![]);
    while !rest.is_empty() {
        let (piece, after) = rest.split_at(rest.floor_char_boundary(PART));
        out.push(piece);
        rest = after;
    }
    out
}

impl Shelf {
    /// Keeps something on a page, or changes what `id` says. Nothing for a body takes it back.
    pub(crate) fn jot(&self, work: &Work, page: u32, id: Option<i64>, body: Option<&str>) -> R<i64> {
        let change = self.begin_for(work)?;
        let same = work.same.as_ref().ok_or("run `ferry look` first")?;
        let sql = "select value from yours.fact where about = ? and what = 'jot' and spot = ? and value <> ''";
        let was = id.map(|id| self.db.one(sql, params![same, id], |r| r.get::<_, String>(0))).transpose()?.flatten();
        if id.is_some() && was.is_none() {
            return Err("That isn't on this page any more".into());
        }
        let was = was.as_deref().and_then(head);
        let id = id.map_or_else(fresh, Ok)?;
        let keep = |what: &str, spot: i64, value: String| -> R<()> {
            let at = self.reading_tick(same, what, spot)?;
            self.keep(&Fact { about: same.clone(), what: what.into(), spot, value, at }).map(drop)
        };
        let mut value = String::new();
        if let Some(body) = body {
            let (all, first) = (pieces(body), fresh()?);
            let parts = i64::try_from(all.len())?;
            if !(1..=PARTS).contains(&parts) {
                return Err("That's too long for one note. Make it two".into());
            }
            for (spot, piece) in (first..).zip(all) {
                keep(JOTTED, spot, piece.into())?;
            }
            value = format!("{} {first} {parts}", was.map_or(page, |(page, ..)| page));
        }
        keep(JOT, id, value)?;
        // What it said before is taken back too, so it isn't left where nobody can see it.
        if let Some((_, first, parts)) = was {
            (first..first + parts).try_for_each(|spot| keep(JOTTED, spot, String::new()))?;
        }
        work.chapter.map(|chapter| self.bring_in(chapter)).transpose()?;
        change.finish()?;
        Ok(id)
    }
    /// Nothing, until every part of it is here.
    fn jotted(&self, same: &[u8], id: i64, value: &str, at: i64) -> R<Option<Note>> {
        let Some((page, first, parts)) = head(value) else { return Ok(None) };
        let sql = "select value from yours.fact where about = ? and what = 'jotted' and spot >= ? and spot < ? and value <> ''
            order by spot";
        let all: Vec<String> = self.db.all(sql, params![same, first, first + parts], |r| r.get(0))?;
        let whole = i64::try_from(all.len())? == parts;
        Ok(whole.then(|| Note { id, page, body: all.concat(), at }))
    }
    /// Everything you kept in one chapter, by page and then in the order you made it.
    pub(crate) fn jots_in(&self, work: &Work) -> R<Vec<Note>> {
        work.same.as_ref().map_or(Ok(vec![]), |same| self.jots_about(same))
    }
    pub(super) fn jots_about(&self, same: &[u8]) -> R<Vec<Note>> {
        let sql = "select spot, value, at from yours.fact where about = ? and what = 'jot' and value <> ''";
        let read = |r: &Row| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?));
        let mut out = vec![];
        for (id, value, at) in self.db.all(sql, [same], read)? {
            out.extend(self.jotted(same, id, &value, at)?);
        }
        out.sort_unstable_by_key(|note| (note.page, note.at, note.id));
        Ok(out)
    }
    /// Everything you kept that's on this shelf, or in one series, the latest first. Only what `fits` counts towards `most`.
    /// `cursor` is where to carry on from.
    pub(crate) fn jots(
        &self,
        before: &str,
        most: usize,
        series: Option<i64>,
        fits: impl Fn(&Work, &Note) -> bool,
    ) -> R<Vec<Found>> {
        let (mut at, mut same, mut id) = (i64::MAX, vec![], 0);
        if !before.is_empty() {
            let wrong = "Use the `next` from the previous list of notes";
            let mut all = before.split(':');
            let mut next = || all.next().ok_or(wrong);
            at = next()?.parse().map_err(|_| wrong)?;
            same = unhex(next()?).ok_or(wrong)?;
            id = next()?.parse().map_err(|_| wrong)?;
        }
        let sql = "select about, spot, value, at from yours.fact where what = 'jot' and value <> '' and (at, about, spot) < (?1, ?2, ?3)
            and (?5 is null or about in (select same from work where part = ?5 and same is not null))
            order by at desc, about desc, spot desc limit ?4";
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?));
        let mut out = vec![];
        while out.len() < most {
            let some = self.db.all(sql, params![at, same, id, most as i64, series], read)?;
            for (about, spot, value, seen) in &some {
                (at, id) = (*seen, *spot);
                same.clone_from(about);
                if out.len() < most
                    && let Some((work, print)) = self.jot_opens(about, *spot, value)?
                    && let Some(note) = self.jotted(about, *spot, value, *seen)?
                    && fits(&work, &note)
                {
                    out.push(Found { work, print, note, cursor: format!("{seen}:{}:{spot}", hex(about)) });
                }
                if out.len() == most {
                    return Ok(out);
                }
            }
            if some.len() < most {
                break;
            }
        }
        Ok(out)
    }
    /// The chapter to show it in, and its page. Nothing, if a newer version of the chapter has it too.
    fn jot_opens(&self, same: &[u8], id: i64, value: &str) -> R<Option<(Work, Print)>> {
        let Some(work) = self.db.one(&format!("{WORK} where same = ? limit 1"), [same], Work::read)? else {
            return Ok(None);
        };
        let (own, page) = (work.id, head(value).map_or(1, |(page, ..)| page));
        let newer = self.latest(work)?;
        let sql = "select 1 from yours.fact where about = ? and what = 'jot' and spot = ?";
        if newer.id != own && self.db.one(sql, params![newer.same, id], |_| Ok(()))?.is_some() {
            return Ok(None);
        }
        let work = if newer.id == own {
            Some(newer)
        } else {
            self.db.one(&format!("{WORK} where id = ?"), [own], Work::read)?
        };
        let print = self.pages_of(own)?.get(usize::try_from(page)? - 1).map(|f| f.print);
        Ok(work.zip(print))
    }
    /// Brings what's new in one version to another, at the very same time. `goes` says which page each one is on there.
    pub(in crate::shelf) fn carry_jots(&self, from: &[u8], to: &[u8], goes: impl Fn(i64) -> Option<i64>) -> R<()> {
        let sql = "select what, spot, value, at from yours.fact f where about = ?1 and what in ('jot', 'jotted') and not exists
            (select 1 from yours.fact t where t.about = ?2 and t.what = f.what and t.spot = f.spot and t.at >= f.at)";
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?));
        for (what, spot, mut value, at) in self.db.all(sql, params![from, to], read)? {
            if what == JOT
                && let Some((page, first, parts)) = head(&value)
            {
                let Some(page) = goes(page.into()) else { continue }; // that page is only in the old one
                value = format!("{page} {first} {parts}");
            }
            self.keep(&Fact { about: to.into(), what, spot, value, at })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
