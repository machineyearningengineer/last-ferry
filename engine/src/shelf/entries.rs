//! What you remember about a comic, a film or anything else, whether or not it's here: an entry.
//!
//! An entry has a number of its own, and each thing you said about it is a fact. Two with the same link, such as
//! `anilist:30013`, are one thing, and that's worked out each time it's read, so nothing has to be joined or taken apart.
//! Which series here it's about is worked out too, in `goes.rs`. A series has a number for each entry, made from its name,
//! and its chapters point at that, so another device finds it whatever the folder is called there.
use super::{
    Fact, Shelf,
    rows::{SERIES, Series},
};
use crate::{
    R,
    find::{fold, plain},
};
use ferry_core::Print;
use goes::{Claim, Slot, View};
use rusqlite::{Row, params};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod goes;
#[cfg(test)]
mod tests;

pub(crate) type Id = [u8; 16];
/// What was said last about one part of an entry.
type Last = (i64, String);
/// Something to say: what, its spot and its value.
pub(crate) type Says = (&'static str, i64, String);

/// A thing you remember. It can be several entries that say the same link.
#[derive(Debug)]
pub(crate) struct Entry {
    /// The first of `every`.
    pub(crate) id: Id,
    pub(crate) every: Vec<Id>,
    pub(crate) links: BTreeSet<String>,
    /// You removed it.
    pub(crate) off: bool,
    /// When you last said anything about it.
    pub(crate) at: i64,
    said: BTreeMap<String, Last>,
}
impl Entry {
    /// `entry` is what kind of thing it is.
    pub(crate) fn told(&self, what: &str) -> &str {
        self.said.get(what).map_or("", |(_, value)| value)
    }
}
struct One {
    id: Id,
    said: BTreeMap<(String, i64), Last>,
}
impl One {
    fn off(&self) -> Option<i64> {
        self.said.get(&("off".into(), 0)).filter(|(_, value)| !value.is_empty()).map(|(at, _)| *at)
    }
    fn links(&self) -> impl Iterator<Item = &String> {
        self.said
            .iter()
            .filter(|((what, _), (_, value))| what == "link" && !value.is_empty())
            .map(|(_, (_, link))| link)
    }
}
fn together(all: Vec<One>) -> Option<Entry> {
    let (id, off) = (all.first()?.id, all.first()?.off().is_some());
    let (every, links) = (all.iter().map(|one| one.id).collect(), all.iter().flat_map(One::links).cloned().collect());
    let mut said = BTreeMap::<String, Last>::new();
    for ((what, _), last) in all.into_iter().flat_map(|one| one.said).filter(|((_, spot), _)| *spot == 0) {
        let old = said.entry(what).or_default();
        *old = last.max(std::mem::take(old));
    }
    let at = said.values().map(|(at, _)| *at).max().unwrap_or_default();
    Some(Entry { id, every, links, off, at, said })
}

/// A number that JSON can carry, and never 0.
fn number(parts: &[&[u8]]) -> i64 {
    Print::of(&parts.concat()).as_bytes().iter().take(6).fold(1, |id, byte| id * 256 + i64::from(*byte))
}
/// Where a link goes, so an entry has one for each place it's known.
pub(crate) fn spot(link: &str) -> i64 {
    number(&[link.split(':').next().unwrap_or_default().as_bytes()])
}
/// The number an entry gets from a link, so two devices that were given the same one make the same entry.
pub(crate) fn by_link(link: &str) -> Id {
    let mut id = Id::default();
    id.iter_mut()
        .zip(Print::of(format!("ferry entry {link}").as_bytes()).as_bytes())
        .for_each(|(to, from)| *to = *from);
    id
}
fn named(entry: &Id, title: &str) -> i64 {
    goes::first(number(&[b"entry name ", entry, plain(title).as_bytes()]))
}

impl Shelf {
    /// Everything you remember, in no order. The ones you removed are in it too.
    pub(crate) fn entries(&self) -> R<Vec<Entry>> {
        let ids = self.db.all("select about from yours.fact where what = 'entry'", [], |r| r.get::<_, Vec<u8>>(0))?;
        let mut sets = BTreeMap::<usize, Vec<One>>::new();
        let (mut by_link, mut by_time) = (HashMap::<String, usize>::new(), HashMap::<i64, usize>::new());
        let ids: BTreeSet<Id> = ids.iter().filter_map(|id| id.as_slice().try_into().ok()).collect();
        for (n, id) in ids.into_iter().enumerate() {
            let sql = "select what, spot, value, at from yours.fact where about = ? and what <> 'joined'";
            let read = |r: &Row| Ok(((r.get(0)?, r.get(1)?), (r.get(3)?, r.get(2)?)));
            let one = One { id, said: self.db.all(sql, [id], read)?.into_iter().collect() };
            // What was removed at once comes back at once. What's still there goes by its links.
            let mut with: BTreeSet<usize> = match one.off() {
                Some(at) => by_time.insert(at, n).into_iter().collect(),
                None => one.links().filter_map(|link| by_link.get(link).copied()).collect(),
            };
            let to = with.pop_first().unwrap_or(n);
            let mut all = sets.remove(&to).unwrap_or_default();
            all.extend(with.into_iter().filter_map(|other| sets.remove(&other)).flatten());
            all.push(one);
            for one in &all {
                match one.off() {
                    Some(at) => by_time.extend([(at, to)]),
                    None => by_link.extend(one.links().map(|link| (link.clone(), to))),
                }
            }
            all.sort_by_key(|one| one.id);
            sets.insert(to, all);
        }
        Ok(sets.into_values().filter_map(together).collect())
    }
    /// Says these things about one entry.
    pub(crate) fn note(&self, id: &Id, all: impl IntoIterator<Item = Says>, at: i64) -> R<()> {
        for (what, spot, value) in all {
            self.keep(&Fact { about: id.to_vec(), what: what.into(), spot, value, at })?;
        }
        Ok(())
    }

    fn view(&self, entry: &Id) -> R<View> {
        let mut view = View::default();
        let sql = "select spot, value, at from yours.fact where about = ? and what = 'joined'";
        let read = |r: &Row| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?));
        for (n, value, at) in self.db.all(sql, [entry], read)? {
            let sql = "select count(*) from yours.fact where what = 'is' and spot = ?";
            let all = self.db.one(sql, [n], |r| r.get::<_, i64>(0))?.unwrap_or(0) as usize;
            let sql = "select part, same from yours.fact cross join work on same = about where what = 'is' and yours.fact.spot = ?";
            let read = |r: &Row| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?));
            let mut here = BTreeMap::new();
            // The same chapter can be in a series twice.
            for (part, _) in self.db.all(sql, [n], read)?.into_iter().collect::<BTreeSet<_>>() {
                *here.entry(part).or_default() += 1;
            }
            for part in here.keys() {
                if !view.series.contains_key(part) {
                    let sql = "select title, (select count(distinct same) from work where part = series.id) from series where id = ?";
                    let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?));
                    let (title, chapters) = self.db.one(sql, [part], read)?.unwrap_or_default();
                    view.series.insert(*part, (named(entry, &title), chapters as usize));
                }
            }
            view.slots.push(Slot { n, yes: !value.is_empty(), at, all, here });
        }
        Ok(view)
    }
    /// The entries that chapters of a series point at.
    fn pointed(&self, series: i64) -> R<BTreeSet<Id>> {
        let sql = "select distinct yours.fact.spot from work cross join yours.fact on about = same and what = 'is' where part = ?";
        let mut all = BTreeSet::new();
        for n in self.db.all(sql, [series], |r| r.get::<_, i64>(0))? {
            let sql = "select about from yours.fact where what = 'joined' and spot = ?";
            let ids = self.db.all(sql, [n], |r| r.get::<_, Vec<u8>>(0))?;
            all.extend(ids.iter().filter_map(|id| Id::try_from(id.as_slice()).ok()));
        }
        Ok(all)
    }
    /// Which of these each series here goes by. You can have said two things about one, on two devices.
    pub(crate) fn about_which(&self, all: &[Entry]) -> R<BTreeMap<i64, usize>> {
        let mut best = BTreeMap::<i64, (bool, i64, Id, usize)>::new();
        for (n, entry) in all.iter().enumerate().filter(|(_, entry)| !entry.off) {
            for id in &entry.every {
                for Claim { series, named, at, .. } in self.view(id)?.claims() {
                    let one = (named, at, *id, n);
                    best.entry(series).and_modify(|old| *old = one.max(*old)).or_insert(one);
                }
            }
        }
        Ok(best.into_iter().map(|(series, (.., n))| (series, n)).collect())
    }
    /// Whether anything can be said about a series yet. What's said is written on its chapters.
    pub(crate) fn known(&self, series: &Series) -> R<()> {
        let sql = "select 1 from work where part = ? and same is not null limit 1";
        self.db.one(sql, [series.id], |_| Ok(()))?.ok_or_else(|| "run `ferry look` first".into())
    }
    /// Says that this series is what an entry is about.
    pub(crate) fn join(&self, series: &Series, entry: &Id, at: i64) -> R<()> {
        let view = self.view(entry)?;
        if view.claims().iter().any(|claim| claim.series == series.id && claim.named) {
            return Ok(());
        }
        self.say_about(series, entry, &view, true, at)
    }
    /// Says that it isn't. If nothing was said about it yet, only one of them has to say so.
    pub(crate) fn part(&self, series: &Series, every: &[Id], at: i64) -> R<()> {
        let views = every.iter().map(|id| Ok((id, self.view(id)?))).collect::<R<Vec<_>>>()?;
        let claims = |view: &View| view.claims().iter().any(|claim| claim.series == series.id);
        let new = !views.iter().any(|(_, view)| claims(view) || view.refused(series.id));
        for (n, (id, view)) in views.iter().enumerate() {
            if claims(view) || (new && n == 0) {
                self.say_about(series, id, view, false, at)?;
            }
        }
        Ok(())
    }
    fn say_about(&self, series: &Series, entry: &Id, view: &View, yes: bool, at: i64) -> R<()> {
        let n = view.own(series.id, named(entry, &series.title));
        self.note(entry, [("joined", n, if yes { "1" } else { "" }.into())], at)?;
        self.lead(series.id, n, at)
    }
    /// Points every chapter of a series at a number.
    fn lead(&self, series: i64, n: i64, at: i64) -> R<()> {
        let sql = "insert or ignore into yours.fact(about, what, spot, value, at)
            select same, 'is', ?, '1', ? from work where part = ? and same is not null";
        self.db.run(sql, params![n, at, series]).map(drop)
    }
    /// Points the new chapters of a series at what the others point at, if it goes by its own name. A book with the best
    /// chapters of a series doesn't, so it can't pass them on to the rest of what it holds.
    pub(super) fn follow(&self, series: i64) -> R<()> {
        for entry in self.pointed(series)? {
            for claim in self.view(&entry)?.claims() {
                if claim.series == series && claim.named {
                    self.lead(series, claim.slot, claim.at)?;
                }
            }
        }
        Ok(())
    }
    /// The same chapter with other pages is about the same thing.
    pub(super) fn follows(&self, old: &[u8], new: &[u8]) -> R<()> {
        let sql = "insert or ignore into yours.fact(about, what, spot, value, at)
            select ?, 'is', spot, value, at from yours.fact where about = ? and what = 'is'";
        self.db.run(sql, [new, old]).map(drop)
    }
    /// Series that may have new chapters to point, now that another device said something.
    pub(super) fn unfollowed(&self, fact: &Fact) -> R<()> {
        let sql = match fact.what.as_str() {
            "is" => "update series set checked = 0 where id in (select part from work where same = ?1) and ?2 is not null",
            _ => {
                "update series set checked = 0 where ?1 is not null and id in
                (select part from yours.fact cross join work on same = about where what = 'is' and yours.fact.spot = ?2)"
            }
        };
        self.db.run(sql, params![fact.about, fact.spot]).map(drop)
    }
    /// The series an entry is about, and others that have its name and belong to none. Those are never joined by themselves.
    pub(crate) fn series_for(&self, entry: &Entry, n: usize, which: &BTreeMap<i64, usize>) -> R<[Vec<Series>; 2]> {
        let mine: Vec<i64> = which.iter().filter(|(_, to)| **to == n).map(|(series, _)| *series).collect();
        let sql = "select part from name where folded = ? and kind in (0, 2)";
        let same: BTreeSet<i64> = self
            .db
            .all(sql, [fold(entry.told("title"))], |r| r.get(0))?
            .into_iter()
            .filter(|s| !which.contains_key(s))
            .collect();
        let views = entry.every.iter().map(|id| self.view(id)).collect::<R<Vec<_>>>()?;
        let maybe = same.into_iter().filter(|s| !views.iter().any(|view| view.refused(*s))).collect();
        let read = |ids: Vec<i64>| -> R<Vec<Series>> {
            let one = |id| self.db.one(&format!("{SERIES} where id = ?"), [id], Series::read);
            Ok(ids.into_iter().map(one).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
        };
        Ok([read(mine)?, read(maybe)?])
    }
}
