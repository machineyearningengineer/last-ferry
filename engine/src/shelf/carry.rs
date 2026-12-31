//! Your place in a title, wherever you read it. What you remember says how far you are, and every series here that it's
//! about goes by that: from an app you left, from one folder to another, or from a server to your own files.
//!
//! What's carried is a `done` that says it's old news, so whatever you did yourself wins, on every device. It never says that
//! you opened a page. Taking a link back takes back what it carried, and nothing you read.
use super::{
    Id, LISTS, Shelf,
    entries::spot,
    rows::{Series, WORK, Work},
    yours::Fact,
};
use crate::{R, chapter};
use rusqlite::{Row, params};
use std::collections::{BTreeMap, BTreeSet};

/// When a list says something that nobody knows the time of.
const FIRST: i64 = 1;

impl Shelf {
    /// Every chapter number in a series, and whether you finished one of its editions here. Nothing, if the same number is more
    /// than one chapter: a story that starts again in each volume, or two stories in one folder. Guessing there would
    /// mark something you never read.
    fn counted(&self, series: i64) -> R<Option<Vec<(u32, bool)>>> {
        // What was carried isn't counted, or a place you corrected would come straight back.
        let sql = "select coalesce(renumber, number), chapter, d.at is not null from work
            left join yours.fact d on d.about = same and d.what = 'done' and d.spot = 0 and d.value <> '' and d.at >= ?
            where part = ? and number is not null and chapter is not null";
        let mut all = BTreeMap::<u32, (i64, bool)>::new();
        let read = |r: &Row| Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?));
        for (number, chapter, done) in self.db.all(sql, params![LISTS, series], read)? {
            let one = all.entry(number).or_insert((chapter, false));
            if one.0 != chapter {
                return Ok(None);
            }
            one.1 |= done;
        }
        Ok(Some(all.into_iter().map(|(number, (_, done))| (number, done)).collect()))
    }
    /// This one and any other that says the same link, without those you removed.
    fn one_with(&self, id: &Id) -> R<BTreeSet<Id>> {
        let sql = "select b.about from yours.fact a cross join yours.fact b on b.value = a.value and b.what = 'link'
            where a.about = ? and a.what = 'link' and a.value <> ''";
        let all = self.db.all(sql, [id], |r| r.get::<_, Vec<u8>>(0))?;
        let all = all.iter().filter_map(|id| Id::try_from(id.as_slice()).ok()).chain([*id]).collect::<BTreeSet<_>>();
        let mut out = BTreeSet::new();
        for id in all {
            if self.said_of(&id, "off")?.is_none() {
                out.insert(id);
            }
        }
        Ok(out)
    }
    /// The entries that a series goes by.
    fn remembered_as(&self, series: i64) -> R<BTreeSet<Id>> {
        let mut out = BTreeSet::new();
        for id in self.pointed(series)? {
            if self.claims_of(&id)?.contains(&series) {
                out.extend(self.one_with(&id)?);
            }
        }
        Ok(out)
    }
    /// The last chapter you finished, by what's remembered.
    fn reached_in(&self, all: &BTreeSet<Id>) -> R<Option<u32>> {
        let mut far = None;
        for id in all {
            far = far.max(self.said_of(id, "upto")?.and_then(|n| chapter::written_number(&n)));
        }
        Ok(far)
    }
    /// It was finished somewhere that doesn't count chapters, and nothing of it was opened here.
    fn finished_before(&self, series: i64, all: &BTreeSet<Id>) -> R<bool> {
        let sql = "select 1 from work where part = ? and (seen > 0 or done) limit 1";
        if self.db.one(sql, [series], |_| Ok(()))?.is_some() {
            return Ok(false);
        }
        for id in all {
            if self.said_of(id, "state")?.as_deref() == Some("finished") {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Finishes what's behind your place in this series. A chapter that something was ever said about is left alone, unless
    /// you just said what this series is: then what an earlier link took back can come again, and what no longer
    /// follows is taken back.
    pub(crate) fn carry_place(&self, series: i64, said: bool) -> R<()> {
        let all = self.remembered_as(series)?;
        if all.is_empty() && !said {
            return Ok(());
        }
        let mut far = self.reached_in(&all)?;
        if far.is_none() && said && self.finished_before(series, &all)? {
            far = Some(u32::MAX);
        }
        let clear = self.counted(series)?.is_some();
        let sql = "select work.same, coalesce(renumber, number), d.value, d.at, p.value is not null from work
            left join yours.fact d on d.about = same and d.what = 'done' and d.spot = 0
            left join yours.fact p on p.about = same and p.what = 'place' and p.spot = 0 and p.value <> ''
            where part = ? and same is not null and number is not null";
        type Mark = (Vec<u8>, u32, Option<String>, Option<i64>, bool);
        let rows: Vec<Mark> =
            self.db.all(sql, [series], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        for (same, number, value, at, opened) in rows {
            let behind = clear && far.is_some_and(|far| number <= far);
            let old = at.is_some_and(|at| at < LISTS);
            let done = value.is_some_and(|value| !value.is_empty());
            let (value, at) = match (behind, at) {
                (true, None) => ("1", FIRST + i64::from(number)),
                (true, Some(at)) if said && old && !done => ("1", at + 1),
                (false, Some(at)) if said && old && done && !opened => ("", at + 1),
                _ => continue,
            };
            self.keep(&Fact { about: same.clone(), what: "done".into(), spot: 0, value: value.into(), at })?;
            self.remember(&same)?;
        }
        Ok(())
    }
    /// You finished something in this series, so what you remember about it moves on. It goes as far as there's no chapter in
    /// between that you haven't read: looking at the last one first doesn't finish the rest.
    pub(super) fn onward(&self, series: i64) -> R<()> {
        let all = self.remembered_as(series)?;
        let Some(first) = all.first() else { return Ok(()) };
        let Some(counted) = self.counted(series)? else { return Ok(()) };
        let from = self.reached_in(&all)?;
        let next = counted.iter().skip_while(|(n, _)| from.is_some_and(|from| *n <= from));
        let Some((to, _)) = next.take_while(|(_, done)| *done).last() else { return Ok(()) };
        let at = self.tick()?;
        self.note(first, [("upto", 0, chapter::shown(*to))], at)?;
        let state = self.said_of(first, "state")?;
        if state.is_none_or(|state| state == "want") {
            self.note(first, [("state", 0, "reading".into())], at)?;
        }
        for other in self.all_about(&all)?.into_iter().filter(|other| *other != series) {
            self.carry_place(other, false)?;
        }
        Ok(())
    }
    fn all_about(&self, all: &BTreeSet<Id>) -> R<BTreeSet<i64>> {
        let mut out = BTreeSet::new();
        for id in all {
            out.extend(self.claims_of(id)?);
        }
        Ok(out)
    }
    /// You said something about these, so every series they're about hears it. What you read in any of them counts first.
    pub(crate) fn carry_on(&self, all: impl IntoIterator<Item = Id>) -> R<()> {
        let mut series = BTreeSet::new();
        for id in all {
            let one_with = self.one_with(&id)?;
            series.extend(self.claims_of(&id)?);
            series.extend(self.all_about(&one_with)?);
        }
        series.iter().try_for_each(|one| self.onward(*one))?;
        series.into_iter().try_for_each(|one| self.carry_place(one, true))
    }
    /// Another device moved this one on.
    pub(super) fn unlevel(&self, about: &[u8]) -> R<()> {
        let sql = "update series set checked = 0 where id in (select part from yours.fact j
            cross join yours.fact i on i.what = 'is' and i.spot = j.spot cross join work on same = i.about
            where j.about = ? and j.what = 'joined')";
        self.db.run(sql, [about]).map(drop)
    }
    /// A place that was only carried here isn't one you were at.
    pub(super) fn carried(&self, work: &Work) -> R<bool> {
        let Some(same) = &work.same else { return Ok(false) };
        let sql = "select 1 from yours.fact where about = ? and what = 'done' and spot = 0 and value <> '' and at < ?";
        Ok(self.db.one(sql, params![same, LISTS], |_| Ok(()))?.is_some())
    }
    /// The one to open next in a series. Nothing, if you haven't started or there's no more.
    pub(crate) fn now_in(&self, series: &Series) -> R<Option<Work>> {
        let sql = format!("{WORK} where part = ? and seen > 0 order by seen desc limit 1");
        let Some(last) = self.db.one(&sql, [series.id], Work::read)? else {
            return if series.done > 0 { self.past(series, None) } else { Ok(None) };
        };
        let last = self.latest(last)?;
        // Finished, but going through it again.
        let again = last.at.page.is_some_and(|p| u64::from(p) < last.pages);
        if last.at.done && !again { self.past(series, Some(&last)) } else { Ok(Some(last)) }
    }
    /// The first one after what was carried. `last` is the one you finished here, if you did.
    pub(super) fn past(&self, series: &Series, last: Option<&Work>) -> R<Option<Work>> {
        let next = match last {
            None => None,
            Some(last) => {
                let Some((next, _)) = self.beside(last)?.1 else { return Ok(None) };
                // Going through it again, or there's nothing carried in the way.
                if self.carried(last)? || next.at.page.is_some() || !next.at.done || !self.carried(&next)? {
                    return Ok(Some(next));
                }
                Some(next)
            }
        };
        let sql = "select id from chapter where part = ?1 and done = 0 and spot > coalesce(
            (select spot from chapter where id = ?2),
            (select spot from chapter where part = ?1 and done = 1 order by spot desc limit 1)) order by spot limit 1";
        let id: Option<i64> = self.db.one(sql, params![series.id, next.and_then(|next| next.chapter)], |r| r.get(0))?;
        Ok(self.chapters(&series.place, id.into_iter().collect())?.pop().map(|c| c.work))
    }

    /// Writes down where else a comic says it's known, in place of what it said before.
    pub(super) fn on_sites(&self, work: i64, links: &BTreeSet<String>) -> R<()> {
        self.db.run("delete from web where work = ?", [work])?;
        for link in links {
            self.db.run("insert into web values(?, ?)", params![work, link])?;
        }
        Ok(())
    }
    /// Joins a series to the one entry that has its link. A tracker's number says what something is, and a name doesn't, so
    /// this is the only time nobody is asked. It's old news too: once you say it isn't, it never comes back.
    pub(super) fn meet(&self, series: i64) -> R<()> {
        let sql = "select link from work cross join web on web.work = work.id where part = ?";
        let links: BTreeSet<String> = self.db.all(sql, [series], |r| r.get(0))?.into_iter().collect();
        // Two numbers from one place: it's a book of several stories, or somebody was wrong.
        let places: BTreeSet<_> = links.iter().map(|link| spot(link)).collect();
        if links.is_empty() || places.len() < links.len() || !self.pointed(series)?.is_empty() {
            return Ok(());
        }
        let mut found = BTreeSet::new();
        for link in &links {
            let sql = "select about from yours.fact where what = 'link' and value = ?";
            for id in self.db.all(sql, [link], |r| r.get::<_, Vec<u8>>(0))? {
                if let Ok(id) = Id::try_from(id.as_slice()) {
                    found.extend(self.one_with(&id)?.first().copied());
                }
            }
        }
        if let (Some(id), 1) = (found.first(), found.len())
            && let Some(one) = self.series_by(series)?
            && !self.refuses(id, series)?
        {
            self.join(&one, id, FIRST)?;
        }
        Ok(())
    }
    /// Something new may be remembered about what's here.
    pub(crate) fn meet_all(&self) -> R<()> {
        self.db.run(
            "update series set checked = 0 where id in (select part from web join work on work.id = web.work)",
            [],
        )?;
        self.veil()
    }
}

#[cfg(test)]
mod tests;
