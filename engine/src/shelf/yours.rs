//! Where you are in everything, and what you marked.
use super::{
    Shelf,
    rows::{SERIES, Series, WORK, Work},
};
use crate::R;
use ferry_core::Print;
use rusqlite::{Row, params};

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
/// A page you marked.
pub(crate) struct Mark {
    pub(crate) work: Work,
    pub(crate) page: u32,
    pub(crate) print: Print,
    pub(crate) seen: i64,
}

/// What a work is known by, whatever it's called and wherever it is.
pub(super) fn same(pages: impl IntoIterator<Item = Print>) -> Print {
    Print::of(&pages.into_iter().flat_map(|p| *p.as_bytes()).collect::<Vec<u8>>())
}

impl Shelf {
    /// The index keeps a copy of where you are, so a screen of covers can be drawn without counting.
    pub(super) fn recall(&self, work: i64, same: &Print) -> R<()> {
        let sql = "update work set same = ?1, page = p.page, done = coalesce(p.done, 0), seen = p.seen
            from (select 1) left join yours.place p on p.work = ?1 where id = ?2";
        self.db.run(sql, params![same.as_bytes(), work]).map(drop)
    }
    fn same_as(&self, work: i64) -> R<Vec<u8>> {
        let same = self.db.one("select same from work where id = ?", [work], |r| r.get::<_, Option<Vec<u8>>>(0))?;
        same.flatten().ok_or_else(|| "run `ferry look` first".into())
    }
    /// Remembers the page you're on. Getting to the last one finishes it, unless you only `skipped` there.
    pub(crate) fn read_to(&self, work: &Work, page: u32, skipped: bool) -> R<At> {
        let pages = u32::try_from(work.pages).unwrap_or(u32::MAX);
        let page = page.clamp(1, pages.max(1));
        let done = page >= pages && !skipped;
        let sql = "insert into yours.place(work, page, pages, done, seen) values(?, ?, ?, ?, unixepoch('subsec') * 1000)
            on conflict(work) do update set page = excluded.page, pages = excluded.pages, done = done or excluded.done, seen = excluded.seen";
        self.changed(work, |same| self.db.run(sql, params![same, page, pages, done]))
    }
    /// As if you'd never opened it.
    pub(crate) fn unread(&self, work: &Work) -> R<At> {
        self.changed(work, |same| self.db.run("delete from yours.place where work = ?", [same]))
    }
    /// Your own file is written first. The copy in the index follows, for every work with the same pages.
    fn changed(&self, work: &Work, change: impl FnOnce(&[u8]) -> R<usize>) -> R<At> {
        let same = self.same_as(work.id)?;
        self.begin()?;
        let done = change(&same).and_then(|_| {
            let sql = "update work set page = p.page, done = coalesce(p.done, 0), seen = p.seen
                from (select 1) left join yours.place p on p.work = ?1 where same = ?1";
            self.db.run(sql, [&same])
        });
        self.db.run(if done.is_ok() { "commit" } else { "rollback" }, [])?;
        done?;
        let read = |r: &Row| Ok(At { page: r.get(0)?, done: r.get(1)? });
        Ok(self.db.one("select page, done from work where id = ?", [work.id], read)?.unwrap_or_default())
    }

    pub(crate) fn mark(&self, work: &Work, page: u32, off: bool) -> R<()> {
        let same = self.same_as(work.id)?;
        let sql = if off {
            "delete from yours.mark where work = ? and page = ?"
        } else {
            "insert into yours.mark values(?, ?, unixepoch('subsec') * 1000) on conflict do nothing"
        };
        self.db.run(sql, params![same, page]).map(drop)
    }
    /// The pages you marked in one work.
    pub(crate) fn marks_in(&self, work: &Work) -> R<Vec<u32>> {
        let sql = "select page from yours.mark where work = (select same from work where id = ?) order by page";
        self.db.all(sql, [work.id], |r| r.get(0))
    }
    /// Everything you marked, the latest first. One that isn't on this shelf any more is kept, but not shown.
    pub(crate) fn marks(&self, before: i64, most: usize) -> R<Vec<Mark>> {
        let sql = "select work, page, seen from yours.mark where seen < ? order by seen desc limit ?";
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?, r.get(2)?));
        let mut out = vec![];
        for (same, page, seen) in self.db.all(sql, params![before, most as i64], read)? {
            let work = self.db.one(&format!("{WORK} where same = ? limit 1"), [same], Work::read)?;
            let Some(work) = work else { continue };
            let found = self.pages_of(work.id)?;
            if let Some(f) = usize::try_from(page).ok().and_then(|n: usize| found.get(n.checked_sub(1)?)) {
                out.push(Mark { print: f.print, work, page, seen });
            }
        }
        Ok(out)
    }

    /// What to carry on with, the latest first: the work you're in the middle of, or the next one if you finished it.
    pub(crate) fn reading(&self, most: usize) -> R<Vec<(Series, Work)>> {
        let sql = format!("{SERIES} where seen > 0 order by seen desc limit ?");
        let mut out = vec![];
        for series in self.db.all(&sql, [most as i64], Series::read)? {
            out.extend(self.now_in(&series)?.map(|work| (series, work)));
        }
        Ok(out)
    }
    /// The one to open next in a series. Nothing, if you haven't started or there's no more.
    pub(crate) fn now_in(&self, series: &Series) -> R<Option<Work>> {
        let sql = format!("{WORK} where part = ? and seen > 0 order by seen desc limit 1");
        let Some(last) = self.db.one(&sql, [series.id], Work::read)? else { return Ok(None) };
        // Finished, but going through it again.
        let again = last.at.page.is_some_and(|p| u64::from(p) < last.pages);
        Ok(if last.at.done && !again { self.beside(&last)?.1 } else { Some(last) })
    }
    /// The works before and after this one in its series.
    pub(crate) fn beside(&self, work: &Work) -> R<(Option<Work>, Option<Work>)> {
        let to = |sign, way| {
            let part = "part = (select part from work where id = ?)";
            let sql = format!("{WORK} where {part} and spot {sign} ? order by part {way}, spot {way} limit 1");
            self.db.one(&sql, params![work.id, work.spot], Work::read)
        };
        Ok((to("<", "desc")?, to(">", "asc")?))
    }

    /// The series a work is in.
    pub(crate) fn series_of(&self, work: i64) -> R<Option<Series>> {
        self.db.one(&format!("{SERIES} where id = (select part from work where id = ?)"), [work], Series::read)
    }
    pub(crate) fn series_at(&self, place: &[u8]) -> R<Option<Series>> {
        self.db.one(&format!("{SERIES} where place = ?"), [place], Series::read)
    }
    /// A folder's name, so your choice still holds if everything above it moves.
    fn chosen(series: &Series) -> String {
        String::from_utf8_lossy(&series.place).into_owned()
    }
    pub(crate) fn turn(&self, series: &Series, way: Option<Way>) -> R<()> {
        let key = Self::chosen(series);
        match way {
            Some(way) => self.db.run("insert or replace into yours.way values(?, ?)", [&key, way.name()]),
            None => self.db.run("delete from yours.way where series = ?", [&key]),
        }
        .map(drop)
    }
    /// The way you chose for a series, if you did.
    pub(crate) fn way(&self, series: &Series) -> R<Option<Way>> {
        let read = |r: &Row| r.get::<_, String>(0);
        let way = self.db.one("select way from yours.way where series = ?", [Self::chosen(series)], read)?;
        Ok(way.and_then(|w| Way::read(&w)))
    }
}
