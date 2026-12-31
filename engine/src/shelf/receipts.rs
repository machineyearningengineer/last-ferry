//! An import and its receipt live beside the same facts in yours.db. Each batch commits both or neither.
//! Only the proposed fields are staged. The backup, its original addresses and receipt never go into sync.
mod list;
mod preconditions;

use super::{Entry, Fact, Id, Says, Shelf};
use crate::R;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
struct Edit {
    what: String,
    spot: i64,
    value: String,
    at: i64,
    old: Option<(i64, String)>,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Item {
    id: Id,
    group: Vec<Id>,
    edits: Vec<Edit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<String>,
}
impl Item {
    pub(crate) fn new(id: Id, prior: Option<&Entry>, changes: Vec<(Says, i64)>) -> Self {
        let group = prior.map(|e| e.every.clone()).unwrap_or_default();
        let edits = changes
            .into_iter()
            .map(|((what, spot, value), at)| {
                let old = prior.and_then(|e| Some((e.when(what)?, e.told(what).into())));
                Edit { what: what.into(), spot, value, at, old }
            })
            .collect();
        Self { id, group, edits, before: None }
    }
    fn write(&self, shelf: &Shelf) -> R<()> {
        for e in &self.edits {
            let value =
                Fact { about: self.id.to_vec(), what: e.what.clone(), spot: e.spot, value: e.value.clone(), at: e.at };
            if !value.fits() || !shelf.keep(&value)? {
                return Err("A remembered title changed. Review the backup again".into());
            }
        }
        Ok(())
    }
    fn undo(&self, shelf: &Shelf, current: Option<&Entry>) -> R<bool> {
        let Some(entry) = current.filter(|e| !e.off) else { return Ok(false) };
        // A link that found its series by itself came with the import, so it goes with it.
        let sql = "select what, spot, at, value from yours.fact where about = ? and not (what = 'joined' and at < ?)";
        let facts = shelf.db.all(sql, params![self.id, super::LISTS], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?))
        })?;
        let matches = |e: &Edit| {
            facts
                .iter()
                .any(|(what, spot, at, value)| *what == e.what && *spot == e.spot && *at == e.at && *value == e.value)
        };
        let at = shelf.tick()?;
        if self.group.is_empty() {
            // A new entry can only be removed whole. A later rename, personal correction or association keeps it alive.
            if entry.every != [self.id] || facts.len() != self.edits.len() || !self.edits.iter().all(matches) {
                return Ok(false);
            }
            shelf.note(&self.id, [("off", 0, "1".into())], at)?;
            return Ok(true);
        }
        if entry.every != self.group {
            return Ok(false);
        }
        let mut clean = true;
        for e in &self.edits {
            if !matches(e) || (e.spot == 0 && (entry.when(&e.what) != Some(e.at) || entry.told(&e.what) != e.value)) {
                clean = false;
                continue;
            }
            // Record a new fact so older paired devices cannot put the imported value back.
            let value = e.old.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
            shelf.keep(&Fact { about: self.id.to_vec(), what: e.what.clone(), spot: e.spot, value, at })?;
        }
        Ok(clean)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Receipt {
    pub(crate) state: String,
    pub(crate) total: usize,
    pub(crate) skipped: usize,
    pub(crate) committed: usize,
    pub(crate) undone: usize,
    pub(crate) conflicts: usize,
    #[serde(default)]
    started: Option<i64>,
    /// Where the list came from. Only Mihon had receipts before this was written down.
    #[serde(default = "mihon")]
    pub(crate) from: String,
    snapshot: String,
}

fn mihon() -> String {
    "Mihon".into()
}

impl Shelf {
    /// Entry values and their clocks, including link removals. Changes outside history don't invalidate a preview.
    pub(crate) fn history_snapshot(&self) -> R<String> {
        let sql = "select f.about, f.what, f.spot, f.at, f.value from yours.fact e cross join yours.fact f
                   on f.about = e.about where e.what = 'entry'";
        let mut rows = self.db.all(sql, [], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        // A different SQLite query plan must not invalidate the same history.
        rows.sort_unstable();
        Ok(ferry_core::Print::of(&serde_json::to_vec(&rows)?).to_string())
    }

    pub(crate) fn start_history(&self, from: &str, key: &str, items: &mut [Item], skipped: usize) -> R<Receipt> {
        self.db.run(
            "create table if not exists yours.mihon_job(
            operation text primary key, shelf text not null, receipt text not null, expires integer, unique(expires,operation)) without rowid",
            [],
        )?;
        self.db.run(
            "create table if not exists yours.mihon_item(
            operation text not null, n integer not null, body text not null, primary key(operation,n)) without rowid",
            [],
        )?;
        // Unfinished work has no deadline. Reclaim expired undo data on the next approved import, never on preview.
        let sql = "select operation from yours.mihon_job where expires <= unixepoch()";
        for old in self.db.all(sql, [], |r| r.get::<_, String>(0))? {
            self.db.run("delete from yours.mihon_item where operation = ?", [&old])?;
            self.db.run("delete from yours.mihon_job where operation = ?", [&old])?;
        }
        let receipt = Receipt {
            state: "partial".into(),
            total: items.len(),
            skipped,
            committed: 0,
            undone: 0,
            conflicts: 0,
            started: Some(self.next_start()?),
            from: from.into(),
            snapshot: preconditions::VERSION.into(),
        };
        let sql = "insert or ignore into yours.mihon_job values(?,?,?,null)";
        if self.db.run(sql, params![key, self.folder(), serde_json::to_string(&receipt)?])? == 0 {
            return Err("This import was already started. Check its status before continuing".into());
        }
        let entries = self.entries()?;
        let index = preconditions::Index::new(&entries);
        for (n, item) in items.iter_mut().enumerate() {
            item.before = Some(index.fingerprint(item)?);
            self.db.run(
                "insert into yours.mihon_item values(?,?,?)",
                params![key, n as i64, serde_json::to_string(item)?],
            )?;
        }
        Ok(receipt)
    }

    pub(crate) fn history_receipt(&self, key: &str) -> R<Receipt> {
        let exists = "select 1 from yours.sqlite_schema where name = 'mihon_job'";
        let missing = "This shelf has no such import. Select the backup to review it again";
        self.db.one(exists, [], |_| Ok(()))?.ok_or(missing)?;
        let sql = "select receipt, expires is not null and expires <= unixepoch() from yours.mihon_job where operation = ? and shelf = ?";
        let (raw, expired): (String, bool) =
            self.db.one(sql, params![key, self.folder()], |r| Ok((r.get(0)?, r.get(1)?)))?.ok_or(missing)?;
        if expired {
            return Err("The 30 days for undo have passed".into());
        }
        Ok(serde_json::from_str(&raw)?)
    }
    fn checkpoint(&self, key: &str, job: &Receipt) -> R<()> {
        let done = matches!(job.state.as_str(), "complete" | "cancelled" | "undone");
        let sql = "update yours.mihon_job set receipt = ?, expires = case when ? then unixepoch() + 30 * 86400 end
                   where operation = ? and shelf = ?";
        if self.db.run(sql, params![serde_json::to_string(job)?, done, key, self.folder()])? != 1 {
            return Err("The import changed. Check its status again".into());
        }
        Ok(())
    }
    pub(crate) fn advance_history(&self, key: &str, job: &mut Receipt, mode: &str, batch: usize) -> R<()> {
        if mode == "status" {
            return Ok(());
        }
        if mode == "cancel" {
            if job.state == "cancelled" {
                return Ok(());
            }
            if job.state != "partial" {
                return Err("Only an unfinished import can be cancelled".into());
            }
            self.db.run(
                "delete from yours.mihon_item where operation = ? and n >= ?",
                params![key, job.committed as i64],
            )?;
            job.state = "cancelled".into();
            return self.checkpoint(key, job);
        }
        let undo = mode == "undo";
        if (undo && job.state == "undone") || (!undo && job.state == "complete") {
            return Ok(());
        }
        if !undo && job.state != "partial" {
            return Err("This import was cancelled or undone".into());
        }
        let legacy = job.snapshot != preconditions::VERSION;
        if !undo && legacy && self.history_snapshot()? != job.snapshot {
            return Err("Reading history changed. Review the remaining titles again, or undo this import".into());
        }
        let (from, to) = ferry_integrations::batch(job.total, job.committed, job.undone, batch, undo)
            .ok_or("Check the saved import")?;
        let sql = "select body from yours.mihon_item where operation = ? and n >= ? and n < ? order by n";
        let mut rows: Vec<String> = self.db.all(sql, params![key, from as i64, to as i64], |r| r.get(0))?;
        if rows.len() != to - from {
            return Err("Part of the saved import is missing".into());
        }
        let entries = self.entries()?;
        let index = (!undo && !legacy).then(|| preconditions::Index::new(&entries));
        let current = if undo {
            rows.reverse();
            entries.iter().map(|e| (e.id, e)).collect::<BTreeMap<_, _>>()
        } else {
            BTreeMap::new()
        };
        let mut told = vec![];
        for raw in rows {
            let item: Item = serde_json::from_str(&raw)?;
            told.push(item.id);
            if undo {
                job.conflicts += usize::from(!item.undo(self, current.get(&item.id).copied())?);
                job.undone += 1;
            } else {
                if let Some(index) = &index
                    && item.before.as_ref() != Some(&index.fingerprint(&item)?)
                {
                    return Err("A pending title changed. Review the backup again, or undo this import".into());
                }
                item.write(self)?;
                job.committed += 1;
            }
        }
        if undo {
            self.db.run("delete from yours.mihon_item where operation = ? and n >= ?", params![key, from as i64])?;
            job.state = if job.undone == job.committed { "undone" } else { "undoing" }.into();
        } else if job.committed == job.total {
            job.state = "complete".into();
        } else if legacy {
            job.snapshot = self.history_snapshot()?;
        }
        // The series they're about go by the new place, or back to the one before.
        self.carry_on(told)?;
        if !undo {
            self.meet_all()?;
        }
        self.checkpoint(key, job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::tests::Temp;
    use std::{env, path::Path, process::Command};

    #[test]
    fn legacy_receipts_still_require_the_whole_snapshot() -> R<()> {
        let temp = Temp::new();
        let shelf = Shelf::open(&temp.0, Path::new("/comics"))?;
        let change = shelf.begin()?;
        let mut items = [Item::new([1; 16], None, vec![(("entry", 0, "comic".into()), 1)])];
        let mut job = shelf.start_history("Mihon", "old", &mut items, 0)?;
        items[0].before = None;
        shelf.db.run("update yours.mihon_item set body = ?", [serde_json::to_string(&items[0])?])?;
        assert!(shelf.advance_history("old", &mut job, "resume", 1).is_err());
        job.snapshot = shelf.history_snapshot()?;
        shelf.note(&[2; 16], [("entry", 0, "comic".into())], 1)?;
        assert!(shelf.advance_history("old", &mut job, "resume", 1).is_err());
        job.snapshot = shelf.history_snapshot()?;
        shelf.advance_history("old", &mut job, "resume", 1)?;
        assert_eq!(job.committed, 1);
        change.finish()
    }

    #[test]
    fn only_finished_receipts_expire() -> R<()> {
        let temp = Temp::new();
        let shelf = Shelf::open(&temp.0, Path::new("/comics"))?;
        let change = shelf.begin()?;
        let mut items = [Item::new([1; 16], None, vec![(("entry", 0, "comic".into()), 1)])];
        let mut done = shelf.start_history("Mihon", "one", &mut items, 0)?;
        shelf.advance_history("one", &mut done, "resume", 1)?;
        shelf.start_history("Mihon", "two", &mut items, 0)?;
        shelf.db.run("update yours.mihon_job set expires = 1 where expires is not null", [])?;
        assert!(shelf.history_receipt("one").is_err());
        let jobs = shelf.history_jobs(0, 10)?;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].0, "two");
        assert_eq!(shelf.history_receipt("two")?.state, "partial");
        shelf.start_history("Mihon", "three", &mut items, 0)?;
        let exists = |key: &str| shelf.db.one("select 1 from yours.mihon_item where operation = ?", [key], |_| Ok(()));
        assert!(exists("one")?.is_none());
        assert!(exists("two")?.is_some());
        assert_eq!(shelf.entries()?.len(), 1);
        change.finish()
    }

    // Exit the test child without unwinding or closing the connection. This exercises the SQLite
    // boundary on disk, including a caller that never gets the answer after a successful commit.
    #[test]
    fn receipts_survive_exit_either_side_of_commit() -> R<()> {
        const PHASE: &str = "FERRY_MIHON_TEST_PHASE";
        const TEST: &str = "shelf::receipts::tests::receipts_survive_exit_either_side_of_commit";
        let open = |home: &Path| Shelf::open(home, Path::new("/comics"));
        if let Ok(phase) = env::var(PHASE) {
            let home = env::current_dir()?;
            assert!(home.starts_with(env::temp_dir().canonicalize()?));
            assert!(home.file_name().is_some_and(|name| name.to_string_lossy().starts_with("ferry-shelf-")));
            let shelf = open(&home)?;
            let change = shelf.begin()?;
            let mut job = shelf.history_receipt("trial")?;
            let mode = if phase.starts_with("undo") { "undo" } else { "resume" };
            shelf.advance_history("trial", &mut job, mode, 1)?;
            if phase.ends_with("after") {
                change.finish()?;
            }
            std::process::exit(41)
        }
        let temp = Temp::new();
        std::fs::create_dir_all(&temp.0)?;
        let home = temp.0.canonicalize()?;
        let shelf = open(&home)?;
        let change = shelf.begin()?;
        let mut items = [1, 2].map(|n| {
            Item::new([n; 16], None, vec![(("entry", 0, "comic".into()), 1), (("title", 0, format!("Title {n}")), 1)])
        });
        shelf.start_history("Mihon", "trial", &mut items, 0)?;
        change.finish()?;
        drop(shelf);
        for (phase, applied, undone) in [
            ("apply-before", 0, 0),
            ("apply-after", 1, 0),
            ("apply-before", 1, 0),
            ("apply-after", 2, 0),
            ("undo-before", 2, 0),
            ("undo-after", 2, 1),
            ("undo-before", 2, 1),
            ("undo-after", 2, 2),
        ] {
            let status = Command::new(env::current_exe()?)
                .args(["--exact", TEST])
                .current_dir(&home)
                .env(PHASE, phase)
                .status()?;
            assert_eq!(status.code(), Some(41));
            let shelf = open(&home)?;
            let job = shelf.history_receipt("trial")?;
            assert_eq!((job.committed, job.undone), (applied, undone));
            assert_eq!(shelf.entries()?.iter().filter(|entry| !entry.off).count(), applied - undone);
        }
        Ok(())
    }
}
