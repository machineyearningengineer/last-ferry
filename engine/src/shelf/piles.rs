//! Piles: comics you put together by hand, in your own order. A pile has a number of its own, and each thing you said about it
//! is a fact, so it syncs like the rest of what's yours. Nobody else is told, and no file moves.
//!
//! Whether a comic is in a pile and where it is there are two facts. With one, moving it on a device that hadn't heard you
//! took it off would put it back. research/proofs/Pile.tla is the model of it.
use super::{
    Fact, Shelf,
    rows::{SERIES, Series},
};
use crate::{
    R,
    answers::{hex, unhex},
    find::plain,
};
use ferry_core::Print;
use rusqlite::{Row, params};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(crate) mod order;
pub(crate) mod portable;
#[cfg(test)]
mod tests;

pub(crate) type Id = [u8; 16];

/// What there is to say about a pile. Another part of Ferry that says what goes in a file or a pack asks here.
pub(crate) const WHAT: [&str; 6] = ["pile", "called", "note", "face", "in", "order"];

/// A comic in a pile. It may not be on this shelf.
#[derive(Debug, Clone)]
pub(crate) struct Member {
    /// Made from its first chapter when it was put in.
    pub(crate) number: i64,
    pub(crate) title: String,
    /// The series here that it is.
    pub(crate) part: Option<i64>,
    order: String,
}
#[derive(Debug, Clone)]
pub(crate) struct Pile {
    pub(crate) id: Id,
    /// Empty, if you never named it.
    pub(crate) called: String,
    pub(crate) note: String,
    /// The comic whose cover you picked.
    pub(crate) face: Option<i64>,
    /// You removed it.
    pub(crate) off: bool,
    /// When you last changed anything about it.
    pub(crate) at: i64,
    pub(crate) all: Vec<Member>,
}
impl Pile {
    /// One that nobody named is only its comics, so with one left there's no pile. That's worked out each time, not written
    /// down, so another device that adds one in the meantime still has it.
    pub(crate) fn shows(&self) -> bool {
        !self.off && (self.all.len() > 1 || !self.called.is_empty() || !self.note.is_empty())
    }
    /// What to call it.
    pub(crate) fn title(&self) -> String {
        match self.all.as_slice() {
            _ if !self.called.is_empty() => self.called.clone(),
            [] => "Empty pile".into(),
            [one] => one.title.clone(),
            [one, two] => format!("{} and {}", one.title, two.title),
            [one, more @ ..] => format!("{} and {} more", one.title, more.len()),
        }
    }
    pub(crate) fn has(&self, series: &Series) -> bool {
        self.all.iter().any(|one| one.part == Some(series.id))
    }
}
/// Where in a pile something goes.
pub(crate) enum Goes<'a> {
    /// Where it is, or at the end if it's new.
    Along,
    Last,
    Before(&'a Series),
    /// Where it was when it was taken off.
    Back,
}
/// A number that JSON can carry, and never 0.
fn number(same: &[u8]) -> i64 {
    let print = Print::of(&[b"pile ", same].concat());
    print.as_bytes().iter().take(6).fold(1, |id, byte| id * 256 + i64::from(*byte))
}

impl Shelf {
    /// Every pile, the last changed first. The ones you removed are in it too.
    pub(crate) fn piles(&self) -> R<Vec<Pile>> {
        let ids = self.db.all("select about from yours.fact where what = 'pile'", [], |r| r.get::<_, Vec<u8>>(0))?;
        let mut names = None;
        let ids = ids.iter().filter_map(|id| Id::try_from(id.as_slice()).ok());
        let mut all = ids.map(|id| self.read_pile(id, &mut names)).collect::<R<Vec<_>>>()?;
        all.sort_by_key(|pile| (std::cmp::Reverse(pile.at), pile.id));
        Ok(all)
    }
    fn read_pile(&self, id: Id, names: &mut Option<HashMap<String, i64>>) -> R<Pile> {
        let sql = "select what, spot, value, at from yours.fact where about = ?";
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get(3)?));
        let mut pile =
            Pile { id, called: String::new(), note: String::new(), face: None, off: true, at: 0, all: vec![] };
        let (mut inside, mut orders) = (vec![], BTreeMap::new());
        for (what, spot, value, at) in self.db.all(sql, [id], read)? {
            pile.at = pile.at.max(at);
            match what.as_str() {
                "pile" => pile.off = value.is_empty(),
                "called" => pile.called = value,
                "note" => pile.note = value,
                "face" => pile.face = value.parse().ok(),
                "in" if !value.is_empty() => inside.push((spot, value)),
                "order" => drop(orders.insert(spot, value)),
                _ => {}
            }
        }
        for (number, value) in inside {
            let (same, title) = value.split_once(' ').unwrap_or((&value, ""));
            let part = self.in_pile(&unhex(same).unwrap_or_default(), title, names)?;
            let order = orders.remove(&number).unwrap_or_default();
            pile.all.push(Member { number, title: title.into(), part, order });
        }
        pile.all.sort_by(|a, b| (&a.order, a.number).cmp(&(&b.order, b.number)));
        // Two devices can have found the same comic by different chapters.
        let mut had = BTreeSet::new();
        pile.all.retain(|one| one.part.is_none_or(|part| had.insert(part)));
        Ok(pile)
    }
    /// The series here that something in a pile is: the one its chapter is in, or else the only one with its name.
    fn in_pile(&self, same: &[u8], title: &str, names: &mut Option<HashMap<String, i64>>) -> R<Option<i64>> {
        let sql = "select part, series.title from work join series on series.id = part where same = ?";
        let mut all = self.db.all(sql, [same], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        all.sort();
        let best = all.iter().find(|one| plain(&one.1) == plain(title)).or(all.first());
        if let Some((part, _)) = best {
            return Ok(Some(*part));
        }
        if names.is_none() {
            let mut some = HashMap::new();
            for (id, title) in
                self.db.all("select id, title from series", [], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
            {
                // With two of one name there's no telling which it was.
                some.entry(plain(&title)).and_modify(|n| *n = 0).or_insert(id);
            }
            *names = Some(some);
        }
        Ok(names.as_ref().and_then(|names| names.get(&plain(title)).copied()).filter(|n| *n != 0))
    }
    pub(crate) fn pile(&self, id: &Id) -> R<Option<Pile>> {
        let sql = "select 1 from yours.fact where about = ? and what = 'pile'";
        let there = self.db.one(sql, [id], |_| Ok(()))?;
        there.map(|()| self.read_pile(*id, &mut None)).transpose()
    }
    /// The exact destinations of a Finder drop. A folder's slash is part of the
    /// prefix, so "Book" never picks up "Book 2". One folder can hold many series.
    pub(crate) fn file_drop(&self, id: &Id, names: &[String]) -> R<()> {
        let change = self.begin()?;
        let pile = self.pile(id)?.filter(Pile::shows).ok_or("That pile is no longer on your shelf")?;
        let mut seen = BTreeSet::new();
        for name in names {
            if name.is_empty() || name.contains('/') || matches!(name.as_str(), "." | "..") {
                return Err("That isn't a file on the shelf".into());
            }
            // File paths are blobs. '/' is immediately before '0' in byte order.
            let sql = "select w.part from file f join work w on w.id = f.work
                       where (f.path = ? or (f.path >= ? and f.path < ?)) and w.part is not null";
            let parts: Vec<i64> = self.db.all(
                sql,
                [name.as_bytes(), format!("{name}/").as_bytes(), format!("{name}0").as_bytes()],
                |r| r.get(0),
            )?;
            if parts.is_empty() {
                return Err("A dropped item has no readable comics".into());
            }
            for part in parts {
                if seen.insert(part) {
                    let series = self.series_by(part)?.ok_or("A dropped comic is no longer here")?;
                    if !pile.has(&series) {
                        self.put_in(id, &series, &Goes::Along)?;
                    }
                }
            }
        }
        change.finish()
    }
    /// A series, by its number in the index.
    pub(crate) fn series_by(&self, part: i64) -> R<Option<Series>> {
        self.db.one(&format!("{SERIES} where id = ?"), [part], Series::read)
    }
    /// Says these things about a pile. Without one, it's a new pile.
    pub(crate) fn heap(&self, id: Option<Id>, says: &[(&'static str, String)]) -> R<Id> {
        let mut new = Id::default();
        getrandom::fill(&mut new).map_err(|_| "couldn't make a pile")?;
        let (id, at) = (id.unwrap_or(new), self.tick()?);
        for (what, value) in says {
            self.pile_says(&id, what, 0, value.clone(), at)?;
        }
        Ok(id)
    }
    fn pile_says(&self, id: &Id, what: &str, spot: i64, value: String, at: i64) -> R<()> {
        self.keep(&Fact { about: id.to_vec(), what: what.into(), spot, value, at }).map(drop)
    }
    /// Puts a series in a pile, or moves it there.
    pub(crate) fn put_in(&self, id: &Id, series: &Series, goes: &Goes) -> R<()> {
        let pile = self.pile(id)?.ok_or("There's no such pile")?;
        let sql = "select same from work where part = ? and same is not null order by spot limit 1";
        let same: Vec<u8> = self.db.one(sql, [series.id], |r| r.get(0))?.ok_or("run `ferry look` first")?;
        let old = pile.all.iter().find(|one| one.part == Some(series.id));
        let (number, at) = (old.map_or_else(|| number(&same), |one| one.number), self.tick()?);
        if old.is_none() {
            if pile.all.iter().any(|one| one.number == number) {
                return Err("These series share a first chapter. Ferry can't tell them apart in this pile".into());
            }
            let value = crate::entry::title(&format!("{} {}", hex(&same), series.title));
            self.pile_says(id, "in", number, value, at)?;
        }
        let sql = "select value from yours.fact where about = ? and what = 'order' and spot = ?";
        let was = self.db.one(sql, params![id, number], |r| r.get::<_, String>(0))?;
        let rest: Vec<&Member> = pile.all.iter().filter(|one| one.number != number).collect();
        let gap = match goes {
            Goes::Along if old.is_some() => return Ok(()),
            Goes::Back if was.is_some_and(|was| order::sound(&was)) => return Ok(()),
            Goes::Before(other) if other.id == series.id => return Ok(()),
            Goes::Before(other) => {
                rest.iter().position(|one| one.part == Some(other.id)).ok_or("`before` isn't in that pile")?
            }
            _ => rest.len(),
        };
        let beside = |n: Option<usize>| n.and_then(|n| rest.get(n)).map(|one| one.order.as_str());
        let new = order::between(beside(gap.checked_sub(1)), beside(Some(gap)), number);
        if new.len() <= order::LONG {
            return self.pile_says(id, "order", number, new, at);
        }
        let mut all: Vec<i64> = rest.iter().map(|one| one.number).collect();
        all.insert(gap, number);
        all.iter()
            .enumerate()
            .try_for_each(|(n, number)| self.pile_says(id, "order", *number, order::nth(n, *number), at))
    }
    /// Takes a comic off a pile, and says whether it was on it.
    pub(crate) fn take_off(&self, id: &Id, member: i64) -> R<bool> {
        let Some(pile) = self.pile(id)? else { return Ok(false) };
        let Some(one) = pile.all.iter().find(|one| one.number == member) else { return Ok(false) };
        let (at, sql) =
            (self.tick()?, "select spot, value from yours.fact where about = ? and what = 'in' and value <> ''");
        // The same comic may have been put in by another chapter on another device.
        for (spot, value) in self.db.all(sql, [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (same, title) = value.split_once(' ').unwrap_or((&value, ""));
            let part = || self.in_pile(&unhex(same).unwrap_or_default(), title, &mut None);
            if spot == member || (one.part.is_some() && part()? == one.part) {
                self.pile_says(id, "in", spot, String::new(), at)?;
            }
        }
        Ok(true)
    }
}
