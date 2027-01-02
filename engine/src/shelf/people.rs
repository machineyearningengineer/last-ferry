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
    /// Only withdraw chapters previously listed here and absent from every sibling shelf.
    pub(crate) fn unique_to(&self, key: &str, scope: &str) -> R<HashSet<Print>> {
        let sql = "select a.release from yours.listed a where a.shelf=?1 and a.who=?2 and a.scope=?3
                   and not exists (select 1 from yours.listed b where b.shelf=?1 and b.who=?2
                                   and b.release=a.release and b.scope<>?3)";
        let rows = self.db.all(sql, [self.folder(), key, scope], |r| r.get::<_, [u8; 32]>(0))?;
        Ok(rows.into_iter().map(Print::from_bytes).collect())
    }
    /// Writes down everything on somebody's shelf, in place of what they had before.
    pub(crate) fn lists(&self, key: &str, scope: &str, all: &[Print]) -> R<()> {
        let change = self.begin()?;
        let here = [self.folder(), key, scope];
        self.db.run("delete from yours.listed where shelf=? and who=? and scope=?", here)?;
        for release in all {
            self.db.run(
                "insert or ignore into yours.listed values(?,?,?,?)",
                params![self.folder(), key, scope, release.as_bytes()],
            )?;
        }
        let sql = "select release from yours.listed where shelf=? and who=?";
        let releases = self.db.all(sql, [self.folder(), key], |r| r.get::<_, [u8; 32]>(0))?;
        let mut has = HashSet::new();
        for release in releases.iter().copied().map(Print::from_bytes) {
            let sql = "select same from work where release = ? and same is not null";
            let here = self.db.one(sql, [release.as_bytes()], |r| r.get::<_, Vec<u8>>(0))?;
            has.extend(here.or(self.twin(&release)?.map(|same| same.as_bytes().to_vec())));
        }
        self.db.run("delete from yours.theirs where shelf = ? and who = ?", [self.folder(), key])?;
        for same in has {
            self.db.run("insert into yours.theirs values(?, ?, ?)", params![self.folder(), key, same])?;
        }
        change.finish()
    }
    /// Other people whose shelf had these pages when we last heard from them, and when that was. It's what they told us, so it
    /// says who to ask if yours goes. It never means a copy is safe, and nothing may be deleted because of it.
    pub(crate) fn listed_by(&self, same: &Print) -> R<Vec<(String, Option<u64>)>> {
        let sql = "select who from yours.theirs where shelf = ? and same = ? order by who";
        let all = self.db.all(sql, params![self.folder(), same.as_bytes()], |r| r.get::<_, String>(0))?;
        let mut out = vec![];
        for key in all {
            if self.device(|link| link.rsplit_once('#').is_some_and(|(_, its)| its == key))?.is_none() {
                let said = self.own(&format!("heard {key}"))?.unwrap_or_default();
                let (at, name) = said.split_once(' ').unwrap_or_default();
                out.push((name.into(), at.parse().ok()));
            }
        }
        Ok(out)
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
