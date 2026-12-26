//! These names and numbers belong to the reader. Rebuild them from the reader's records when the index changes.
use super::{Series, Shelf};
use crate::{
    R,
    about::Kind,
    chapter::{self, Slot, Told},
    find::fold,
};
use rusqlite::params;
use std::collections::BTreeMap;

impl Shelf {
    pub(crate) fn rename(&self, series: &Series, title: &str) -> R<()> {
        self.choose(series, "nickname", 0, title)
    }

    pub(crate) fn personal_details(&self, series: &Series, by: Option<&str>, synopsis: Option<&str>) -> R<()> {
        if let Some(by) = by {
            self.choose(series, "byline", 0, by)?;
        }
        if let Some(text) = synopsis {
            self.choose(series, "synopsis", 0, text)?;
        }
        Ok(())
    }
    /// Both the original and the reader's title find the same series.
    pub(super) fn personal_name(&self, series: i64, title: &str, kind: Kind) -> R<()> {
        let code = kind as i64;
        self.db.run("update name set yours = 0 where part = ? and kind = ? and yours = 1", params![series, code])?;
        if !title.is_empty() {
            let folded = fold(title);
            let sql = "select id from name where part = ? and kind = ? and folded = ?";
            if self.db.one(sql, params![series, code, folded], |r| r.get::<_, i64>(0))?.is_none() {
                let id = self.name_it(series, kind, title, &folded)?;
                self.db.run("update name set yours = 1 where id = ?", [id])?;
            }
        }
        Ok(())
    }

    /// All editions keep their original chapter together, even when you give two chapters the same number.
    /// Only numbers on the page and reading order change. The original names still decide which work is a publisher's fix.
    pub(super) fn corrected(&self, series: i64, told: &mut [Told], ids: &[i64]) -> R<Vec<Slot>> {
        let original = chapter::arrange(told);
        let sql = "select w.id, n.at, n.value, w.renumber from work w
            left join yours.fact n on n.about = w.same and n.what = 'renumber' and n.spot = 0
            where w.part = ? and (n.at is not null or w.renumber is not null)";
        let read = |r: &rusqlite::Row| {
            Ok((
                r.get::<_, i64>(0)?,
                (r.get::<_, Option<i64>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<u32>>(3)?),
            ))
        };
        let all: BTreeMap<_, _> = self.db.all(sql, [series], read)?.into_iter().collect();
        if all.is_empty() {
            return Ok(original);
        }
        let mut numbers = BTreeMap::new();
        for (id, slot) in ids.iter().zip(&original) {
            if let Some((Some(at), Some(text), _)) = all.get(id) {
                let latest = numbers.entry(&slot.key).or_insert((*at, text));
                *latest = (*latest).max((*at, text));
            }
        }
        for ((id, slot), t) in ids.iter().zip(&original).zip(told.iter_mut()) {
            let old = all.get(id).and_then(|(_, _, number)| *number);
            let number = numbers.get(&slot.key).and_then(|(_, text)| chapter::written_number(text));
            if number != old {
                self.db.run("update work set renumber = ? where id = ?", params![number, id])?;
            }
            if let Some(n) = number {
                t.front.clear();
                t.number = Some(n);
            }
        }
        if numbers.values().all(|(_, text)| text.is_empty()) {
            return Ok(original);
        }
        let mut ordered = chapter::arrange(told);
        for (slot, was) in ordered.iter_mut().zip(&original) {
            slot.key.extend_from_slice(&was.key);
        }
        Ok(ordered)
    }
}
