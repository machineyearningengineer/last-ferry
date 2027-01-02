//! A pile invitation grants access to a fixed set of releases, never to later additions.
use super::{Shelf, piles::Pile};
use crate::{R, answers::unhex, parts};
use ferry_core::{
    Print, SecretKey,
    format::{Latest, Library},
    list,
    verdict::next_number,
};
use rusqlite::params;
use std::{collections::HashSet, time::SystemTime};

impl Shelf {
    pub(crate) fn select_for(&self, scope: Print, pile: &Pile, key: &SecretKey) -> R<usize> {
        let tx = self.begin()?;
        let mut parts = HashSet::new();
        let missing = "Choose a pile whose comics are all here, signed and visible to guests";
        if !pile.shows() || pile.all.is_empty() {
            return Err(missing.into());
        }
        for one in &pile.all {
            let part = one.part.ok_or(missing)?;
            // A title match is fine for a personal reading list, never for granting access.
            let sql = "select value from yours.fact where about = ? and what = 'in' and spot = ?";
            let fact: String = self.db.one(sql, params![pile.id, one.number], |r| r.get(0))?.ok_or(missing)?;
            let same = fact.split_once(' ').and_then(|(s, _)| unhex(s)).ok_or(missing)?;
            let sql = "select 1 from work where part = ? and same = ? and away = 0";
            self.db.one(sql, params![part, same], |_| Ok(()))?.ok_or(missing)?;
            parts.insert(part);
        }
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for one in self.items()? {
            if !one.private && parts.contains(&one.part) {
                seen.insert(one.part);
                self.db.run(
                    "insert or ignore into selected values (?,?)",
                    params![scope.as_bytes(), one.item.release.as_bytes()],
                )?;
                items.push(one.item);
            }
        }
        if seen != parts {
            return Err(missing.into());
        }
        let count = items.len();
        let by = key.public();
        let last = self.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
        let number = next_number(last, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs());
        let save = |raw: &[u8]| self.set(&format!("offer {scope} {}", Print::of(raw)), std::str::from_utf8(raw)?);
        let (items, parts) = if count <= parts::SHORT {
            (items, None)
        } else {
            let mut prints = vec![];
            for raw in parts::cut(&items)? {
                save(&raw)?;
                prints.push(Print::of(&raw));
            }
            (vec![], Some(prints))
        };
        let raw = list::seal(
            &Library { by, name: "Reading list".into(), number, items, parts, about: None, links: None },
            key,
        )?;
        save(&raw)?;
        let now = Latest { shelf: Some(Print::of(scope.as_bytes())), by, number, list: Print::of(&raw) };
        self.set(&format!("offer {scope} newest"), std::str::from_utf8(&list::seal(&now, key)?)?)?;
        self.set("number", &number.to_string())?;
        self.unset("newest")?;
        tx.finish()?;
        Ok(count)
    }
    pub(crate) fn end_selection(&self, scope: Print) -> R<()> {
        let tx = self.begin()?;
        self.db.run("delete from selected where scope = ?", [scope.as_bytes()])?;
        self.unset_all(&format!("offer {scope} "))?;
        tx.finish()
    }
    pub(crate) fn offered(&self, scope: Print, what: &str) -> R<Option<String>> {
        let Some(raw) = self.own(&format!("offer {scope} {what}"))? else { return Ok(None) };
        // Hide the catalogue if even one chapter is no longer visible.
        let sql = "select 1 from selected g where scope = ? and not exists
            (select 1 from work w join series s on s.id = w.part where w.release = g.release
             and s.checked = 1 and s.private = 0 and w.away = 0) limit 1";
        Ok(self.db.one(sql, [scope.as_bytes()], |_| Ok(()))?.is_none().then_some(raw))
    }
    pub(crate) fn selected(&self, scope: Print, print: Print) -> R<bool> {
        let sql = "select 1 from work w join series s on s.id = w.part join selected g on g.release = w.release
            where g.scope = ?1 and s.checked = 1 and s.private = 0 and w.away = 0
            and (w.release = ?2 or w.id in (select work from page where print = ?2)) limit 1";
        Ok(self.db.one(sql, params![scope.as_bytes(), print.as_bytes()], |_| Ok(()))?.is_some())
    }
}
