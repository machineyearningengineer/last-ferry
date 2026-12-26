//! Where you are in everything, and what you marked.
use super::{
    Shelf, liked,
    rows::{SERIES, Series, WORK, Work},
};
use crate::R;
use ferry_core::Print;
use rusqlite::{Row, params};
use std::collections::BTreeSet;

/// Which way the pages go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    /// Like English.
    Ltr,
    /// Like most manga.
    Rtl,
    /// One long strip.
    Down,
}
impl Way {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Way::Ltr => "ltr",
            Way::Rtl => "rtl",
            Way::Down => "down",
        }
    }
    pub(crate) fn read(name: &str) -> Option<Way> {
        [Way::Ltr, Way::Rtl, Way::Down].into_iter().find(|w| w.name() == name)
    }
}
/// How far you are in one work.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct At {
    /// The first is 1. Nothing, if you haven't opened it.
    pub(crate) page: Option<u32>,
    /// You got to the end once.
    pub(crate) done: bool,
}
/// A chapter you've opened: its page, out of how many, whether you finished it, and when.
pub(crate) type Reached = (Print, u32, u32, bool, i64);
/// A page you marked.
pub(crate) struct Mark {
    pub(crate) work: Work,
    pub(crate) page: u32,
    pub(crate) print: Print,
    pub(crate) seen: i64,
}

/// What a work is known by, whatever it's called and wherever it is.
pub(crate) fn same(pages: impl IntoIterator<Item = Print>) -> Print {
    Print::of(&pages.into_iter().flat_map(|p| *p.as_bytes()).collect::<Vec<u8>>())
}

/// When you really read something that was put back, which is a new fact about an old time. It only counts beside a place
/// that was written at the same moment.
pub(super) const WHEN: &str = "when";
/// Copies where you are from your own file into the index, for every work with these pages.
const RECALL: &str = "update work set page = cast(p.value as integer), done = d.value is not null,
    seen = coalesce(cast(w.value as integer), p.at) from (select 1)
    left join yours.fact p on p.about = ?1 and p.what = 'place' and p.spot = 0 and p.value <> ''
    left join yours.fact w on w.about = ?1 and w.what = 'when' and w.spot = 0 and w.at = p.at
        and w.value glob '[1-9]*' and w.value not glob '*[^0-9]*' and length(w.value) < 17 and cast(w.value as integer) <= w.at
    left join yours.fact d on d.about = ?1 and d.what = 'done' and d.spot = 0 and d.value <> '' where same = ?1";

/// One thing you did, or took back. For each `about`, `what` and `spot`, the latest one wins.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Fact {
    pub(crate) about: Vec<u8>,
    pub(crate) what: String,
    pub(crate) spot: i64,
    pub(crate) value: String,
    pub(crate) at: i64,
}

impl Fact {
    /// Small enough to be one of ours. What it's about may be something this version has never heard of.
    pub(crate) fn fits(&self) -> bool {
        // A page that can't be one would stop every screen that shows it.
        let page = match self.what.as_str() {
            "place" => self.value.is_empty() || self.value.parse::<u32>().is_ok_and(|page| page > 0),
            "mark" => u32::try_from(self.spot).is_ok_and(|page| page > 0),
            "retitle" | "nickname" | "byline" => self.value.is_empty() || crate::correct::title(&self.value),
            "jacket" => self.value.is_empty() || Print::read(&self.value).is_some(),
            "renumber" => self.value.is_empty() || crate::chapter::written_number(&self.value).is_some(),
            "order" => super::piles::order::sound(&self.value),
            _ => true,
        };
        page && self.about.len() <= 64
            && self.what.len() <= 16
            && self.value.len() <= 500
            && (0..1 << 53).contains(&self.at)
    }
}

impl Shelf {
    /// The index keeps a copy of where you are, so a screen of covers can be drawn without counting.
    pub(super) fn recall(&self, work: i64, same: &Print) -> R<()> {
        let sql = "update work set same = ?1, retitle = (select nullif(value, '') from yours.fact
            where about = ?1 and what = 'retitle' and spot = 0) where id = ?2";
        self.db.run(sql, params![same.as_bytes(), work])?;
        self.remember(same.as_bytes())?;
        self.db.run(&liked::RECHECK, params![same.as_bytes(), work])?;
        self.put_back(work, same)
    }
    pub(super) fn remember(&self, same: &[u8]) -> R<()> {
        self.db.run(RECALL, [same]).map(drop)
    }
    /// A scan can replace a file or reuse its row between opening a chapter and taking the writer's lock.
    pub(super) fn begin_for(&self, work: &Work) -> R<super::change::Change<'_>> {
        let change = self.begin()?;
        let same = work.same.as_ref().ok_or("run `ferry look` first")?;
        let sql = "select 1 from work where id = ? and release is ? and same = ? and pages = ? and chapter is ?";
        let release = work.release.as_ref().map(Print::as_bytes);
        let key = params![work.id, release, same, i64::try_from(work.pages)?, work.chapter];
        self.db.one(sql, key, |_| Ok(()))?.ok_or("This chapter changed. Open it again")?;
        Ok(change)
    }
    /// Later than everything that was here before, even if this computer's clock is slow. So what you do now always beats
    /// what you can see.
    pub(crate) fn tick(&self) -> R<i64> {
        let sql = "select max(cast(unixepoch('subsec') * 1000 as integer), coalesce((select max(at) + 1 from yours.fact), 0))";
        Ok(self.db.one(sql, [], |r| r.get(0))?.unwrap_or_default())
    }
    /// Keeps a fact if it's later than the one that's here, and says whether it was. Two devices that were told the same
    /// things agree, whatever order they heard them in.
    pub(super) fn keep(&self, f: &Fact) -> R<bool> {
        let sql = "insert into yours.fact(about, what, spot, value, at) values(?, ?, ?, ?, ?)
            on conflict do update set value = excluded.value, at = excluded.at where (excluded.at, excluded.value) > (at, value)";
        let new = self.db.run(sql, params![f.about, f.what, f.spot, f.value, f.at])? > 0;
        // A publisher’s fix can inherit a title after the chapter list has already been ordered.
        if new && f.what == "retitle" {
            self.db.run("update work set retitle = nullif(?, '') where same = ?", params![f.value, f.about])?;
        }
        if new && f.what == "renumber" {
            self.db
                .run("update series set stale = 1 where id in (select part from work where same = ?)", [&f.about])?;
        }
        if new && f.what == "private" {
            self.private_told()?;
        }
        Ok(new)
    }
    /// Everything you did, always in the same order.
    pub(crate) fn facts(&self) -> R<Vec<Fact>> {
        let sql = "select about, what, spot, value, at from yours.fact order by about, what, spot";
        let read =
            |r: &Row| Ok(Fact { about: r.get(0)?, what: r.get(1)?, spot: r.get(2)?, value: r.get(3)?, at: r.get(4)? });
        self.db.all(sql, [], read)
    }
    /// Takes in what another device of yours knows, and says how much of it was news.
    pub(crate) fn hear(&self, all: &[Fact]) -> R<usize> {
        let change = self.begin()?;
        let news = self.heard(all)?;
        change.finish()?;
        Ok(news)
    }
    /// The same, as part of a bigger change.
    pub(crate) fn heard(&self, all: &[Fact]) -> R<usize> {
        let (mut news, mut read, mut told, mut names) = (0, BTreeSet::new(), BTreeSet::new(), None);
        for f in all.iter().filter(|f| f.fits()) {
            if self.keep(f)? {
                news += 1;
                if ["place", "done", "mark", WHEN].contains(&f.what.as_str()) {
                    let sql = "select chapter from work where same = ? and chapter is not null";
                    read.extend(self.db.all(sql, [&f.about], |r| r.get::<_, i64>(0))?);
                }
                match f.what.as_str() {
                    "place" | "done" | WHEN => self.remember(&f.about)?,
                    "retitle" | "renumber" => {}
                    what if liked::WHAT.contains(&what) => told.extend(self.meant(&f.about, &mut names)?),
                    "gone" => self.moves(&f.about)?,
                    "is" | "joined" => self.unfollowed(f)?,
                    _ => {}
                }
            }
        }
        read.into_iter().try_for_each(|chapter| self.bring_in(chapter))?;
        told.into_iter().try_for_each(|series| self.chosen(series))?;
        if all.iter().any(|f| f.what == "renumber") {
            self.settle()?;
        }
        self.veil()?;
        Ok(news)
    }
    /// When you last read what this is about, if its place was written at `at`.
    pub(super) fn when(&self, about: &[u8], at: i64) -> R<i64> {
        let sql = "select cast(value as integer) from yours.fact where about = ? and what = ? and spot = 0 and at = ?
            and value glob '[1-9]*' and value not glob '*[^0-9]*' and length(value) < 17 and cast(value as integer) <= at";
        Ok(self.db.one(sql, params![about, WHEN, at], |r| r.get(0))?.unwrap_or(at))
    }
    /// Says something about a device of yours, if it isn't what was said last.
    pub(crate) fn say(&self, about: &[u8], what: &str, value: &str) -> R<()> {
        if self.said_of(about, what)?.unwrap_or_default() != value {
            let (about, what, value) = (about.into(), what.into(), value.into());
            self.keep(&Fact { about, what, spot: 0, value, at: self.tick()? })?;
        }
        Ok(())
    }
    pub(crate) fn said_of(&self, about: &[u8], what: &str) -> R<Option<String>> {
        let sql = "select value from yours.fact where about = ? and what = ? and spot = 0 and value <> ''";
        self.db.one(sql, params![about, what], |r| r.get(0))
    }
    /// Every device of yours: its key and its name.
    pub(crate) fn devices(&self) -> R<Vec<(String, String)>> {
        let sql =
            "select cast(about as text), value from yours.fact where what = 'name' and value <> '' order by about";
        self.db.all(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
    }
    /// Forgets the way in for a new device if it's still this one, and says whether it was. Two can't both use it.
    pub(crate) fn used(&self, pair: &str) -> R<bool> {
        Ok(self.db.run("delete from own where name = 'pair' and value = ?", [pair])? > 0)
    }
    /// Remembers the page you're on. Getting to the last one finishes it, unless you only `skipped` there. Reading it again
    /// doesn't take that back.
    pub(crate) fn read_to(&self, work: &Work, page: u32, skipped: bool) -> R<At> {
        let pages = u32::try_from(work.pages).unwrap_or(u32::MAX);
        let page = page.clamp(1, pages.max(1));
        let done = page >= pages && !skipped;
        let all = [("place", super::places::progress(page.into())), ("done", "1".into())];
        let change = self.begin_for(work)?;
        let at = self.does(work, all.into_iter().take(if done { 2 } else { 1 }))?;
        change.finish()?;
        Ok(at)
    }
    /// Where you are in everything on this shelf you've opened: which chapter, which page of how
    /// many, whether you finished it, and when.
    pub(crate) fn opened(&self) -> R<Vec<Reached>> {
        let sql = "select work.release, work.page, work.pages, work.done, p.at from yours.fact p join work on work.same = p.about
            where p.what = 'place' and p.spot = 0 and p.value <> '' and work.release is not null and work.page is not null";
        self.db.all(sql, [], |r| Ok((Print::from_bytes(r.get(0)?), r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
    }
    /// As if you'd never opened it, whichever edition you read.
    pub(crate) fn unread(&self, work: &Work) -> R<At> {
        let change = self.begin_for(work)?;
        let none = || [("place", String::new()), ("done", String::new())].into_iter();
        for other in self.editions(work)?.iter().filter(|w| w.id != work.id) {
            self.does(other, none())?;
        }
        let at = self.does(work, none())?;
        change.finish()?;
        Ok(at)
    }
    /// For a work selected or checked inside this change.
    pub(super) fn does(&self, work: &Work, all: impl Iterator<Item = (&'static str, String)>) -> R<At> {
        let same = work.same.as_ref().ok_or("run `ferry look` first")?;
        let at = self.tick()?;
        for (what, value) in all {
            if let Some(page) = (what == "place").then_some(&value).and_then(|page| page.parse().ok()) {
                self.now_at(same, page, at)?;
            }
            self.keep(&Fact { about: same.clone(), what: what.into(), spot: 0, value, at })?;
        }
        self.remember(same)?;
        work.chapter.map(|chapter| self.bring_in(chapter)).transpose()?;
        let read = |r: &Row| Ok(At { page: r.get(0)?, done: r.get(1)? });
        Ok(self.db.one("select page, done from work where id = ?", [work.id], read)?.unwrap_or_default())
    }

    pub(crate) fn mark(&self, work: &Work, page: u32, off: bool) -> R<()> {
        let change = self.begin_for(work)?;
        let about = work.same.as_ref().ok_or("run `ferry look` first")?;
        // Marking it twice doesn't move it to the top.
        let sql = "select 1 from yours.fact where about = ? and what = 'mark' and spot = ? and value <> ''";
        if self.db.one(sql, params![about, page], |_| Ok(()))?.is_some() != off {
            return change.finish();
        }
        let value = if off { "" } else { "1" }.into();
        self.keep(&Fact { about: about.clone(), what: "mark".into(), spot: page.into(), value, at: self.tick()? })?;
        work.chapter.map(|chapter| self.bring_in(chapter)).transpose()?;
        change.finish()
    }
    /// The pages you marked in one work.
    pub(crate) fn marks_in(&self, work: &Work) -> R<Vec<u32>> {
        let sql = "select spot from yours.fact where about = ? and what = 'mark' and value <> '' order by spot";
        self.db.all(sql, [&work.same], |r| r.get(0))
    }
    /// Every chapter you opened, in the order of the shelf.
    pub(crate) fn begun(&self) -> R<Vec<Work>> {
        let mut all = self.db.all(&format!("{WORK} where seen > 0"), [], Work::read)?;
        all.sort_by_key(|work| work.spot.clone());
        Ok(all)
    }
    /// Everything you marked, the latest first. One that isn't on this shelf any more is kept, but not shown.
    pub(crate) fn marks(&self, before: i64, most: usize) -> R<Vec<Mark>> {
        let sql = "select about, spot, at from yours.fact where what = 'mark' and value <> '' and at < ? order by at desc limit ?";
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?, r.get(2)?));
        let (mut out, mut had, mut before) = (vec![], BTreeSet::new(), before);
        loop {
            let some = self.db.all(sql, params![before, most as i64], read)?;
            for (same, page, seen) in &some {
                before = *seen;
                let work = self.db.one(&format!("{WORK} where same = ? limit 1"), [same], Work::read)?;
                // The same mark is on every version of a chapter, and it's shown once.
                let Some((work, page)) = work.map(|w| self.marked(w, *page, *seen)).transpose()?.flatten() else {
                    continue;
                };
                let found = self.pages_of(work.id)?;
                if let Some(f) = usize::try_from(page).ok().and_then(|n: usize| found.get(n.checked_sub(1)?))
                    && had.insert((work.id, page))
                {
                    out.push(Mark { print: f.print, work, page, seen: *seen });
                }
                if out.len() == most {
                    return Ok(out);
                }
            }
            if some.len() < most {
                return Ok(out);
            }
        }
    }
    /// What to carry on with, the latest first: the work you're in the middle of, or the next one if you finished it.
    pub(crate) fn reading(&self, most: usize) -> R<Vec<(Series, Work)>> {
        let sql = format!("{SERIES} where seen > 0 order by seen desc limit ?");
        let mut out = vec![];
        for series in self.db.all(&sql, [most as i64], Series::read)? {
            let series = self.front(series)?;
            out.extend(self.now_in(&series)?.map(|work| (series, work)));
        }
        Ok(out)
    }
    /// The one to open next in a series. Nothing, if you haven't started or there's no more.
    pub(crate) fn now_in(&self, series: &Series) -> R<Option<Work>> {
        let sql = format!("{WORK} where part = ? and seen > 0 order by seen desc limit 1");
        let Some(last) = self.db.one(&sql, [series.id], Work::read)? else { return Ok(None) };
        let last = self.latest(last)?;
        // Finished, but going through it again.
        let again = last.at.page.is_some_and(|p| u64::from(p) < last.pages);
        Ok(if last.at.done && !again { self.beside(&last)?.1.map(|(work, _)| work) } else { Some(last) })
    }
    /// The series a work is in.
    pub(crate) fn series_of(&self, work: i64) -> R<Option<Series>> {
        self.db.one(&format!("{SERIES} where id = (select part from work where id = ?)"), [work], Series::read)
    }
    pub(crate) fn series_at(&self, place: &[u8]) -> R<Option<Series>> {
        let series = self.db.one(&format!("{SERIES} where place = ?"), [place], Series::read)?;
        series.map(|series| self.front(series)).transpose()
    }
    pub(crate) fn turn(&self, series: &Series, way: Option<Way>) -> R<()> {
        self.choose(series, "way", 0, way.map_or("", Way::name))
    }
    /// The way you chose for a series, if you did.
    pub(crate) fn way(&self, series: &Series) -> R<Option<Way>> {
        Ok(self.choice(series, "way")?.and_then(|w| Way::read(&w)))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod replacement;
