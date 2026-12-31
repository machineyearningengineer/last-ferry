//! What you remember about a comic, a film or anything else, whether or not it's here: an entry.
//!
//! An entry has a number of its own, and each thing you said about it is a fact. Two with the same link, such as
//! `anilist:30013`, are one thing, and that's worked out each time it's read, so nothing has to be joined or taken apart.
//! Which series here it's about is worked out too, in `goes.rs`. A series has a number for each entry, made from its name,
//! and its chapters point at that, so another device finds it whatever the folder is called there.
use super::{Fact, Shelf, rows::Series};
use crate::{
    R,
    find::{fold, plain},
};
use ferry_core::Print;
use goes::{Claim, Slot, View};
use rusqlite::{Row, params};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod goes;
mod matches;
#[cfg(test)]
mod tests;

pub(crate) type Id = [u8; 16];
/// A list from somewhere else says things long before anybody could have: before this, in 2004.
pub(crate) const LISTS: i64 = 1 << 40;
/// What was said last about one part of an entry.
type Last = (i64, String);
/// Something to say: what, its spot and its value.
pub(crate) type Says = (&'static str, i64, String);

/// A thing you remember. It can be several entries that say the same link.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Entry {
    /// The first of `every`.
    pub(crate) id: Id,
    pub(crate) every: Vec<Id>,
    pub(crate) links: BTreeSet<String>,
    /// The numbers of the places you ever gave it a link for, or took one back from.
    pub(crate) places: BTreeSet<i64>,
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
    /// When that was, or nothing if it was never said. Before `LISTS`, only a list ever said it.
    pub(crate) fn when(&self, what: &str) -> Option<i64> {
        self.said.get(what).map(|(at, _)| *at)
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
/// Which ones are the same thing. Each points at an earlier one of its set, and the first at itself.
struct Sets(Vec<usize>);
impl Sets {
    fn first(&mut self, mut n: usize) -> usize {
        while let Some(up) = self.0.get(n).copied().filter(|up| *up != n) {
            // Half as far next time, so ten thousand with one link are still quick.
            let over = self.0.get(up).copied().unwrap_or(up);
            self.0.iter_mut().skip(n).take(1).for_each(|to| *to = over);
            n = over;
        }
        n
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.first(a), self.first(b));
        self.0.iter_mut().skip(a.max(b)).take(1).for_each(|to| *to = a.min(b));
    }
}
/// The entries in some facts, as they'd be if they were all that's known.
pub(crate) fn entries_in(all: &[Fact]) -> Vec<Entry> {
    let mut ids = BTreeMap::<Id, One>::new();
    for fact in all {
        let Ok(id) = Id::try_from(fact.about.as_slice()) else { continue };
        let said = &mut ids.entry(id).or_insert_with(|| One { id, said: BTreeMap::new() }).said;
        let (last, old) = ((fact.at, fact.value.clone()), said.entry((fact.what.clone(), fact.spot)).or_default());
        *old = last.max(std::mem::take(old));
    }
    gather(ids.into_values().filter(|one| one.said.contains_key(&("entry".into(), 0))).collect())
}
/// Puts together what's one thing.
fn gather(all: Vec<One>) -> Vec<Entry> {
    let (mut sets, mut off) = (Sets((0..all.len()).collect()), HashMap::<String, usize>::new());
    let (mut by_link, mut by_time) = (HashMap::<String, usize>::new(), HashMap::<i64, usize>::new());
    for (n, one) in all.iter().enumerate() {
        // What was removed at once comes back at once. What's still there goes by its links.
        if let Some(at) = one.off() {
            sets.join(*by_time.entry(at).or_insert(n), n);
            off.extend(one.links().map(|link| (link.clone(), n)));
        } else {
            one.links().for_each(|link| sets.join(*by_link.entry(link.clone()).or_insert(n), n));
        }
    }
    let mut out = BTreeMap::<usize, Vec<One>>::new();
    for (n, one) in all.into_iter().enumerate() {
        out.entry(sets.first(n)).or_default().push(one);
    }
    // A device that hadn't heard you removed something can be given a list with it in. That's no reason for it to come back.
    let gone = |all: &Vec<One>| {
        // A shelf association affects recency but never brings a removed title back.
        let only_listed = all.iter().all(|one| {
            one.off().is_none() && one.said.iter().all(|((what, _), (at, _))| what == "joined" || *at < LISTS)
        });
        only_listed.then(|| all.iter().flat_map(One::links).find_map(|link| off.get(link).copied())).flatten()
    };
    for (n, to) in out.iter().filter_map(|(n, all)| Some((*n, gone(all)?))).collect::<Vec<_>>() {
        let more = out.remove(&n).unwrap_or_default();
        out.entry(sets.first(to)).or_default().extend(more);
    }
    out.into_values().filter_map(together).collect()
}
fn together(mut all: Vec<One>) -> Option<Entry> {
    all.sort_by_key(|one| one.id);
    let (id, off) = (all.first()?.id, all.iter().any(|one| one.off().is_some()));
    let (every, links) = (all.iter().map(|one| one.id).collect(), all.iter().flat_map(One::links).cloned().collect());
    let places =
        all.iter().flat_map(|one| one.said.keys()).filter(|(what, _)| what == "link").map(|(_, n)| *n).collect();
    let at = all.iter().flat_map(|one| one.said.values()).map(|(at, _)| *at).max().unwrap_or_default();
    let mut said = BTreeMap::<String, Last>::new();
    for ((what, _), last) in all.into_iter().flat_map(|one| one.said).filter(|((_, spot), _)| *spot == 0) {
        let old = said.entry(what).or_default();
        *old = last.max(std::mem::take(old));
    }
    Some(Entry { id, every, links, places, off, at, said })
}

/// A number that JSON can carry, and never 0.
pub(super) fn short_number(bytes: &[u8]) -> i64 {
    bytes.iter().take(6).fold(1, |id, byte| id * 256 + i64::from(*byte))
}
pub(super) fn number(parts: &[&[u8]]) -> i64 {
    short_number(Print::of(&parts.concat()).as_bytes())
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
        let ids: BTreeSet<Id> = ids.iter().filter_map(|id| id.as_slice().try_into().ok()).collect();
        let sql = "select what, spot, value, at from yours.fact where about = ?";
        let read = |r: &Row| Ok(((r.get(0)?, r.get(1)?), (r.get(3)?, r.get(2)?)));
        let one = |id| Ok(One { id, said: self.db.all(sql, [id], read)?.into_iter().collect() });
        Ok(gather(ids.into_iter().map(one).collect::<R<_>>()?))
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
            let here = self.matches(n)?;
            for part in here.keys() {
                if !view.series.contains_key(part) {
                    let sql = "select title, works from series where id = ?";
                    let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?));
                    let (title, works) = self.db.one(sql, [part], read)?.unwrap_or_default();
                    view.series.insert(*part, (named(entry, &title), works as usize));
                }
            }
            view.slots.push(Slot { n, yes: !value.is_empty(), at, all, here });
        }
        for (part, limit) in view.limits() {
            let sql =
                "select count(*) from (select distinct same from work where part = ? and same is not null limit ?)";
            let chapters = self.db.one(sql, params![part, limit as i64], |r| r.get::<_, i64>(0))?.unwrap_or_default();
            if let Some((_, count)) = view.series.get_mut(&part) {
                *count = chapters as usize;
            }
        }
        Ok(view)
    }
    /// fact_is puts copies of one chapter together, even when they belong to different series.
    fn matches(&self, n: i64) -> R<BTreeMap<i64, usize>> {
        let sql = "select part, about from yours.fact cross join work on same = about
            where what = 'is' and yours.fact.spot = ? order by about";
        let mut seen = BTreeMap::<i64, (usize, Vec<u8>)>::new();
        self.db.each(sql, [n], |row| {
            let (count, last) = seen.entry(row.get(0)?).or_default();
            let same = row.get_ref(1)?.as_blob()?;
            if *count == 0 || last != same {
                *count += 1;
                same.clone_into(last);
            }
            Ok(())
        })?;
        Ok(seen.into_iter().map(|(part, (count, _))| (part, count)).collect())
    }
    /// The series here that this entry is about.
    pub(super) fn claims_of(&self, entry: &Id) -> R<BTreeSet<i64>> {
        Ok(self.view(entry)?.claims().into_iter().map(|claim| claim.series).collect())
    }
    /// You said that it isn't about this one.
    pub(crate) fn refuses(&self, entry: &Id, series: i64) -> R<bool> {
        Ok(self.view(entry)?.refused(series))
    }
    /// The entries that chapters of a series point at.
    pub(super) fn pointed(&self, series: i64) -> R<BTreeSet<Id>> {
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
        let n = view
            .own(series.id, named(entry, &series.title))
            .ok_or("This entry already distinguishes 16 series with that title. No changes were saved")?;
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
        match fact.what.as_str() {
            "is" => self.db.run("update series set checked = 0 where id in (select part from work where same = ?)", [&fact.about]),
            _ => self.db.run("update series set checked = 0 where id in
                (select part from yours.fact cross join work on same = about where what = 'is' and yours.fact.spot = ?)", [fact.spot]),
        }.map(drop)
    }
    /// Whether a series here only has its name, and you haven't said it isn't.
    pub(crate) fn could_be(&self, entry: &Entry, which: &BTreeMap<i64, usize>) -> R<bool> {
        let same: Vec<i64> = self.names_for(entry)?.into_iter().filter(|s| !which.contains_key(s)).collect();
        if same.is_empty() {
            return Ok(false);
        }
        let views = entry.every.iter().map(|id| self.view(id)).collect::<R<Vec<_>>>()?;
        Ok(same.iter().any(|s| !views.iter().any(|view| view.refused(*s))))
    }
    /// The series an entry is about, and others that have its name and belong to none. Those are never joined by themselves.
    pub(crate) fn series_for(&self, entry: &Entry, n: usize, which: &BTreeMap<i64, usize>) -> R<[Vec<Series>; 2]> {
        let mine: Vec<i64> = which.iter().filter(|(_, to)| **to == n).map(|(series, _)| *series).collect();
        let same = self.names_for(entry)?.into_iter().filter(|s| !which.contains_key(s));
        let views = entry.every.iter().map(|id| self.view(id)).collect::<R<Vec<_>>>()?;
        let maybe = same.filter(|s| !views.iter().any(|view| view.refused(*s))).collect();
        let read = |ids: Vec<i64>| -> R<Vec<Series>> {
            Ok(ids.into_iter().map(|id| self.series_by(id)).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
        };
        // One can go by two names, its folder's and the one inside it. What it's called here is the better guess.
        let mut maybe = read(maybe)?;
        maybe.sort_by_key(|s| fold(&s.title) != fold(entry.told("title")));
        Ok([read(mine)?, maybe])
    }
}
