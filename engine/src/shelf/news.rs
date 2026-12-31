//! What happened, for people and agents who follow along.
use super::{NEWS, News, Shelf};
use crate::R;
use rusqlite::params;
use serde_json::Value;

impl Shelf {
    /// Writes something down for people and agents who follow along. The first look at a folder isn't news.
    pub(crate) fn tell(&self, kind: &str, about: &Value) -> R<()> {
        if self.own("known")?.is_none() {
            return Ok(());
        }
        self.db.run("insert into news(at, kind, about) values(unixepoch(), ?, ?)", params![kind, about.to_string()])?;
        self.db.run("delete from news where id <= ?", [self.db.last_id() - NEWS]).map(drop)
    }
    /// What happened after `after`, oldest first.
    pub fn news(&self, after: i64, most: usize) -> R<Vec<News>> {
        let sql = "select id, strftime('%Y-%m-%dT%H:%M:%SZ', at, 'unixepoch'), kind, about from news where id > ? order by id limit ?";
        let rows = self
            .db
            .all(sql, params![after, most as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?;
        rows.into_iter()
            .map(|(id, at, kind, about)| Ok(News { id, at, kind, about: serde_json::from_str(&about)? }))
            .collect()
    }
    /// The first and last news we still have.
    pub fn news_ends(&self) -> R<(i64, i64)> {
        let end = |way| self.db.one(&format!("select id from news order by id {way} limit 1"), [], |r| r.get(0));
        Ok((end("asc")?.unwrap_or(0), end("desc")?.unwrap_or(0)))
    }
}
