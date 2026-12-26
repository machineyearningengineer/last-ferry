//! What's on other people's shelves, as far as they've told us, so you can look at the part of yours that each of them has too.
//! It's by the pages, so a chapter counts whoever signed it, and whether you got it from them or had it already.
use super::Shelf;
use crate::{R, find::plain};
use ferry_core::Print;
use rusqlite::params;
use std::collections::HashSet;

/// Somebody whose shelf has been here.
pub(crate) struct Person {
    pub(crate) key: String,
    pub(crate) name: String,
    /// When they were last heard from.
    pub(crate) heard: Option<u64>,
    /// It's one of your own devices.
    pub(crate) yours: bool,
    pub(crate) series: HashSet<i64>,
}

impl Shelf {
    /// Writes down everything on somebody's shelf, in place of what they had before.
    pub(crate) fn lists(&self, key: &str, all: &[Print]) -> R<()> {
        let mut has = HashSet::new();
        for release in all {
            let sql = "select same from work where release = ? and same is not null";
            let here = self.db.one(sql, [release.as_bytes()], |r| r.get::<_, Vec<u8>>(0))?;
            has.extend(here.or(self.twin(release)?.map(|same| same.as_bytes().to_vec())));
        }
        let change = self.begin()?;
        self.db.run("delete from yours.theirs where shelf = ? and who = ?", [self.folder(), key])?;
        for same in has {
            self.db.run("insert into yours.theirs values(?, ?, ?)", params![self.folder(), key, same])?;
        }
        change.finish()
    }
    /// Everybody whose shelf has something that's on yours, by name.
    pub(crate) fn people(&self) -> R<Vec<Person>> {
        let sql = "select name, value from yours.choice where shelf = ? and name > 'heard ' and name < 'heard!'";
        let all = self.db.all(sql, [self.folder()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = vec![];
        for (key, said) in all {
            let (key, (at, name)) = (key.trim_start_matches("heard "), said.split_once(' ').unwrap_or_default());
            let sql = "select work.part from yours.theirs t cross join work on work.same = t.same where t.shelf = ? and t.who = ?";
            let series: HashSet<i64> = self.db.all(sql, [self.folder(), key], |r| r.get(0))?.into_iter().collect();
            if series.is_empty() {
                continue;
            }
            let device = self.device(|link| link.rsplit_once('#').is_some_and(|(_, its)| its == key))?;
            let (yours, name) = (device.is_some(), device.unwrap_or_else(|| name.into()));
            out.push(Person { key: key.into(), name, heard: at.parse().ok(), yours, series });
        }
        out.sort_by_cached_key(|one| (one.name.to_lowercase(), one.key.clone()));
        Ok(out)
    }
}
impl Person {
    /// By name, or by the start of their key when two people go by the same one.
    pub(crate) fn is(&self, says: &str) -> bool {
        plain(&self.name) == plain(says) || (says.len() >= 8 && self.key.starts_with(says))
    }
}

#[cfg(test)]
mod tests;
