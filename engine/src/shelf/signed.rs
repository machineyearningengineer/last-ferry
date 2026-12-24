//! The signed list of each work, and the shelf that points at all of them.
use super::{
    Shelf,
    rows::{Found, WORK, Work},
    yours::same,
};
use crate::R;
use ferry_core::{Print, PublicKey, format};
use rusqlite::params;
use std::collections::HashSet;

impl Shelf {
    /// A few works that nobody has signed yet.
    pub(crate) fn unsigned(&self, most: usize) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where \"by\" is null order by id limit ?"), [most as i64], Work::read)
    }
    /// The signed list for a work. With nothing in it, the work isn't shared.
    pub(crate) fn sign(&self, work: i64, pages: &[Found], by: PublicKey, raw: Option<&[u8]>) -> R<()> {
        self.recall(work, &same(pages.iter().map(|f| f.print)))?;
        let print = raw.map(|raw| *Print::of(raw).as_bytes());
        let sql = "update work set \"by\" = ?, release = ?, raw = ? where id = ?";
        self.db.run(sql, params![by.to_string(), print, raw, work]).map(drop)
    }
    /// Everything that's shared, for the signed shelf.
    pub(crate) fn items(&self) -> R<Vec<format::Item>> {
        let sql =
            "select \"by\", release, title, series from work where release is not null and away = 0 order by spot";
        let rows = self.db.all(sql, [], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let item = |(by, print, title, series): (String, _, _, _)| {
            let from = PublicKey::read(&by)?;
            Some(format::Item {
                from,
                release: Print::from_bytes(print),
                title,
                series,
                label: None,
                date: None,
                docks: None,
            })
        };
        Ok(rows.into_iter().filter_map(item).collect())
    }
    /// Puts away the parts of your own shelf, and drops the ones that aren't in it any more.
    pub(crate) fn keep_parts(&self, parts: &[(Print, Vec<u8>)]) -> R<()> {
        let mut old: HashSet<String> = self
            .db
            .all("select name from own where name > 'part ' and name < 'part!'", [], |r| r.get(0))?
            .into_iter()
            .collect();
        for (print, raw) in parts {
            let name = format!("part {print}");
            if !old.remove(&name) {
                self.set(&name, std::str::from_utf8(raw)?)?;
            }
        }
        old.iter().try_for_each(|name| self.unset(name))
    }
    /// Your own shelf's list, or one of its parts.
    pub(crate) fn mine(&self, print: &Print) -> R<Option<String>> {
        let print = print.to_string();
        if self.own("list")?.as_ref() == Some(&print) {
            self.own("library")
        } else {
            self.own(&format!("part {print}"))
        }
    }
    pub(crate) fn release(&self, print: &Print) -> R<Option<Vec<u8>>> {
        self.db.one("select raw from work where release = ? limit 1", [print.as_bytes()], |r| r.get(0))
    }
}
