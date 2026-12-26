//! A connection owns a folder by ID, never by its display name. Check every chapter separately
//! before opening the folder. A private folder may have acquired files from another source.
use super::{R, Series, Shelf};
use std::collections::HashSet;

impl Shelf {
    pub(crate) fn series_from_server(&self, id: &str) -> R<Vec<Series>> {
        let places = self.db.all("select place from series order by spot", [], |row| row.get::<_, Vec<u8>>(0))?;
        let mut all = Vec::new();
        for place in places {
            if self.server_of(&place)?.is_some_and(|s| s.split(' ').next() == Some(id))
                && let Some(series) = self.series_at(&place)?
            {
                all.push(series);
            }
        }
        Ok(all)
    }

    pub(crate) fn kept_from(&self, id: &str) -> R<HashSet<String>> {
        let sql = "select value from yours.choice where shelf = ? and name glob ?";
        Ok(self.db.all(sql, [self.folder(), &format!("kept {id}.*")], |row| row.get(0))?.into_iter().collect())
    }

    pub(crate) fn server_chapters(&self, series: &Series) -> R<Vec<(String, String)>> {
        let sql = "select lower(hex(same)), lower(hex(release)) from work where part = ? order by spot";
        self.db.all(sql, [series.id], |r| Ok((r.get(0)?, r.get(1)?)))
    }

    /// A bulk change must never spill over to another folder with the same title or pages.
    pub(crate) fn private_ids(&self) -> R<HashSet<i64>> {
        Ok(self.db.all("select id from series where private = 1", [], |r| r.get(0))?.into_iter().collect())
    }
}
