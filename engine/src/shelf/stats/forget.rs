//! Forgetting how long you read for. Nothing keeps a copy, and the caller empties the log afterwards.
use crate::{R, shelf::Shelf};
use rusqlite::params;
use std::collections::BTreeSet;

impl Shelf {
    pub(super) fn forget_part(&self, series: &str) -> R<()> {
        let sql = "select about, series from yours.spent where shelf = ?";
        let read = |r: &rusqlite::Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, String>(1)?));
        let all: BTreeSet<_> = self.db.all(sql, [self.folder()], read)?.into_iter().collect();
        let names = self.called_now()?;
        let mut going = Vec::new();
        for (about, was) in all {
            if self.part_of(&about, &was, &names)?.0 == series {
                let about: String = about.iter().map(|b| format!("{b:02X}")).collect();
                going.push((about, was));
            }
        }
        // All at once, because finding one chapter's rows means looking at every row there is.
        let sql = "delete from yours.spent where shelf = ? and (hex(about), series) in
            (select value ->> 0, value ->> 1 from json_each(?))";
        self.db.run(sql, params![self.folder(), serde_json::to_string(&going)?]).map(drop)
    }
    /// All of it and when it was counted, for every folder, because one that was moved has no other way to be forgotten.
    /// Where it's still on, it starts again from this day. The caller holds the change.
    pub(super) fn forget_every_shelf(&self, day: &str) -> R<()> {
        self.db.run("delete from yours.spent", [])?;
        self.db.run("delete from yours.counting where ended is not null", [])?;
        self.db.run("update yours.counting set spot = 1, began = ?", [day]).map(drop)
    }
    /// Whether something that was forgotten is still in the files.
    pub(crate) fn still_there(&self) -> R<bool> {
        Ok(self.db.owed()?.is_some())
    }
    /// Whether there's anything here to forget.
    pub(in crate::shelf) fn has_stats(&self) -> R<bool> {
        let sql = "select exists(select 1 from yours.spent where shelf = ?1)
            or exists(select 1 from yours.counting where shelf = ?1 and ended is not null)";
        Ok(self.db.one(sql, [self.folder()], |r| r.get(0))? == Some(true))
    }
    /// This shelf's, for somebody who forgets everything they've read on it. The caller holds the change.
    pub(in crate::shelf) fn forget_stats_now(&self) -> R<()> {
        let on = self.counting()?;
        for table in ["spent", "counting"] {
            self.db.run(&format!("delete from yours.{table} where shelf = ?"), [self.folder()])?;
        }
        if on {
            let today = self.db.one("select date('now', 'localtime')", [], |r| r.get::<_, String>(0))?;
            self.start(&today.ok_or("There's no clock")?)?;
        }
        Ok(())
    }
}
