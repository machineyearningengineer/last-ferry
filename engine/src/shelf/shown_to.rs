//! What another reading app may see, and the files behind it.
use super::{
    Shelf,
    rows::{Found, Series, Stamp, WORK, Work, path},
};
use crate::R;
use ferry_core::Print;
use rusqlite::params;
use std::path::PathBuf;

impl Shelf {
    /// Whether an app may see this series. Until it's worked out whether something new is private, it is.
    pub(crate) fn app_sees(&self, series: &Series, private: bool) -> R<bool> {
        let sql = "select 1 from series where id = ? and (? or private = 0 and checked = 1)";
        Ok(self.db.one(sql, params![series.id, private], |_| Ok(()))?.is_some())
    }
    /// The chapter with these pages, if it's here and the app may see it.
    pub(crate) fn book(&self, same: &Print, private: bool) -> R<Option<Work>> {
        let sql = format!(
            "{WORK} where same = ?1 and away = 0 and (?2 or exists(select 1 from series where series.id = part and private = 0 and checked = 1)) order by id limit 1"
        );
        self.db.one(&sql, params![same.as_bytes(), private], Work::read)
    }
    /// The pages an app can show, in order, and where each one is in Ferry's own count.
    pub(crate) fn pictures(&self, work: &Work) -> R<Vec<(u32, Found)>> {
        let all = (1..).zip(self.pages_of(work.id)?);
        Ok(all.filter(|(_, page)| page.opens()).collect())
    }
    /// The one file a chapter is, if it's a CBZ that isn't known to be damaged.
    pub(crate) fn whole(&self, work: &Work) -> R<Option<(PathBuf, Stamp)>> {
        let sql = "select path, size, changed, touched, inode, hurt from file where work = ? limit 2";
        let read = |r: &rusqlite::Row| Ok((self.root.join(path(r, 0)?), Stamp::read(r, 1)?, r.get::<_, bool>(5)?));
        let mut all = self.db.all(sql, [work.id], read)?;
        let Some((at, stamp, false)) = all.pop().filter(|_| all.is_empty()) else { return Ok(None) };
        let zip = at.extension().is_some_and(|end| end.eq_ignore_ascii_case("cbz") || end.eq_ignore_ascii_case("zip"));
        Ok(zip.then_some((at, stamp)))
    }
}
