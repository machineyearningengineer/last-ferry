//! The pages and chapters you starred. A page's star is a `mark` with the page for its spot. A whole chapter's is a `star`,
//! because an older Ferry refuses a mark on page 0 and passes on a fact it doesn't know.
//!
//! A timestamp alone loses stars made on different devices in the same millisecond.
use super::{Fact, Mark, R, Row, Shelf, WORK, Work, params};
use crate::answers::{hex, unhex};

pub(crate) const STAR: &str = "star";
pub(in crate::shelf) const INDEX: &str = "create index if not exists yours.fact_kept on fact(at, about, spot)
    where what in ('mark', 'star') and value <> ''";

fn cursor(text: &str) -> R<(i64, Vec<u8>, u32)> {
    let wrong = "Use the `next` from the previous list of stars";
    let Some((at, rest)) = text.split_once(':') else {
        // Old cursors meant strictly before this millisecond. A nonempty chapter sorts after the empty blob.
        let at = text.parse::<u64>().map_err(|_| wrong)?;
        return Ok((i64::try_from(at).unwrap_or(i64::MAX), vec![], 0));
    };
    let (same, page) = rest.split_once(':').ok_or(wrong)?;
    let about = unhex(same).filter(|b| b.len() == 32).ok_or(wrong)?;
    Ok((at.parse().map_err(|_| wrong)?, about, page.parse().map_err(|_| wrong)?))
}

impl Shelf {
    /// Stars a page, or the whole chapter if it's 0. `off` takes it back.
    pub(crate) fn mark(&self, work: &Work, page: u32, off: bool) -> R<()> {
        let change = self.begin_for(work)?;
        let about = work.same.as_ref().ok_or("run `ferry look` first")?;
        let (what, spot) = (if page == 0 { STAR } else { "mark" }, i64::from(page));
        // Starring it twice doesn't move it to the top.
        let sql = "select 1 from yours.fact where about = ? and what = ? and spot = ? and value <> ''";
        if self.db.one(sql, params![about, what, spot], |_| Ok(()))?.is_some() != off {
            return change.finish();
        }
        let value = if off { "" } else { "1" }.into();
        let at = self.reading_tick(about, what, spot)?;
        self.keep(&Fact { about: about.clone(), what: what.into(), spot, value, at })?;
        work.chapter.map(|chapter| self.bring_in(chapter)).transpose()?;
        change.finish()
    }
    /// The pages you starred in one work.
    pub(crate) fn marks_in(&self, work: &Work) -> R<Vec<u32>> {
        let sql = "select spot from yours.fact where about = ? and what = 'mark' and value <> '' order by spot";
        self.db.all(sql, [&work.same], |r| r.get(0))
    }
    /// Whether you starred the whole of it.
    pub(crate) fn starred(&self, work: &Work) -> R<bool> {
        let Some(same) = &work.same else { return Ok(false) };
        Ok(self.said_of(same, STAR)?.is_some())
    }
    /// Everything you starred in one series, the latest first.
    pub(crate) fn marks_of(&self, series: &[u8], most: usize) -> R<Vec<Mark>> {
        let sql = "select about, yours.fact.spot, at from work join yours.fact on about = same and what in ('mark', 'star') and value <> ''
            where part = (select id from series where place = ?)";
        let mut all = self.db.all(sql, [series], |r| Ok((r.get::<_, i64>(2)?, r.get::<_, Vec<u8>>(0)?, r.get(1)?)))?;
        all.sort_unstable();
        all.dedup();
        let mut out = vec![];
        for (at, same, spot) in all.into_iter().rev() {
            if out.len() < most {
                out.extend(self.starred_as(&same, spot, at)?);
            }
        }
        Ok(out)
    }
    /// How a star is shown: in the version that opens, on the page it's on there. A carried star has its own fact on the
    /// newer version, and only that one is shown.
    fn starred_as(&self, same: &Vec<u8>, spot: u32, at: i64) -> R<Option<Mark>> {
        let work = self.db.one(&format!("{WORK} where same = ? limit 1"), [same], Work::read)?;
        let Some((work, page)) = work.map(|w| self.marked(w, spot, at)).transpose()?.flatten() else { return Ok(None) };
        // A whole chapter looks like its first page.
        let first = usize::try_from(page.max(1))? - 1;
        let print = self.pages_of(work.id)?.get(first).map(|f| f.print).filter(|_| work.same.as_ref() == Some(same));
        Ok(print.map(|print| Mark { print, work, page, cursor: format!("{at}:{}:{spot}", hex(same)) }))
    }
    /// Everything you starred, the latest first. One that isn't on this shelf any more is kept, but not shown.
    pub(crate) fn marks(&self, before: impl ToString, most: usize) -> R<Vec<Mark>> {
        let sql = "select about, spot, at from yours.fact where what in ('mark', 'star') and value <> '' and (at, about, spot) < (?, ?, ?)
            order by at desc, about desc, spot desc limit ?";
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?, r.get(2)?));
        let mut out = vec![];
        let (mut at, mut about, mut spot) = cursor(&before.to_string())?;
        if most == 0 {
            return Ok(out);
        }
        loop {
            let some = self.db.all(sql, params![at, about, spot, most as i64], read)?;
            for (same, page, seen) in &some {
                at = *seen;
                about.clone_from(same);
                spot = *page;
                out.extend(self.starred_as(same, *page, *seen)?);
                if out.len() == most {
                    return Ok(out);
                }
            }
            if some.len() < most {
                return Ok(out);
            }
        }
    }
}

#[cfg(test)]
mod tests;
