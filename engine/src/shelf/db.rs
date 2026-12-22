//! The only way to the database. Every question has to do work in proportion to its answer, and this is where that's checked.
use crate::R;
use ferry_core::Print;
use rusqlite::{Connection, Params, Row, Statement, StatementStatus};
use std::path::Path;

const SCHEMA: &str = include_str!("schema.sql");
const YOURS: &str = include_str!("yours.sql");

/// Names the shape of the index, so two versions of Ferry never open each other's. Change the schema and this changes.
pub(super) fn shape() -> String {
    let words = SCHEMA.lines().filter_map(|l| l.split("--").next()).flat_map(str::split_whitespace);
    let print = Print::of(words.collect::<Vec<_>>().join(" ").as_bytes()).to_string();
    print.chars().take(8).collect()
}

pub(super) struct Db(Connection);

impl Db {
    pub(super) fn open(at: &Path) -> R<Db> {
        let db = Connection::open(at)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "synchronous", "normal")?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.set_prepared_statement_cache_capacity(64);
        let new: bool = db.query_row("select count(*) = 0 from sqlite_schema", [], |r| r.get(0))?;
        if new {
            db.execute_batch(&format!("begin immediate; {} commit", SCHEMA))?;
        }
        db.execute("attach ? as yours", [at.with_file_name("yours.db").to_string_lossy()])?;
        db.pragma_update(Some("yours"), "journal_mode", "wal")?;
        // Somebody's place in a book can't be fetched again, so this waits for the disk.
        db.pragma_update(Some("yours"), "synchronous", "full")?;
        let new: bool =
            db.query_row("select not exists(select 1 from yours.sqlite_schema where name = 'maker')", [], |r| {
                r.get(0)
            })?;
        if new {
            db.execute_batch(&format!("begin immediate; {YOURS} commit"))?;
        }
        Ok(Db(db))
    }
    pub(super) fn all<T>(&self, sql: &str, with: impl Params, read: impl Fn(&Row) -> rusqlite::Result<T>) -> R<Vec<T>> {
        let mut ask = self.0.prepare_cached(sql)?;
        let out = ask.query_map(with, read)?.collect::<Result<Vec<_>, _>>()?;
        fair(&ask, sql, out.len());
        Ok(out)
    }
    pub(super) fn one<T>(
        &self,
        sql: &str,
        with: impl Params,
        read: impl Fn(&Row) -> rusqlite::Result<T>,
    ) -> R<Option<T>> {
        Ok(self.all(sql, with, read)?.into_iter().next())
    }
    /// Changes something, and says how many rows it changed.
    pub(super) fn run(&self, sql: &str, with: impl Params) -> R<usize> {
        let mut ask = self.0.prepare_cached(sql)?;
        let changed = ask.execute(with)?;
        fair(&ask, sql, changed);
        Ok(changed)
    }
    pub(super) fn last_id(&self) -> i64 {
        self.0.last_insert_rowid()
    }
}

/// Reading rows and throwing them away, or sorting them by hand, means an index is missing. Tests stop here when it happens.
fn fair(ask: &Statement, sql: &str, rows: usize) {
    let (read, sorted) = (ask.reset_status(StatementStatus::FullscanStep), ask.reset_status(StatementStatus::Sort));
    let most = i32::try_from(rows * 2 + 50).unwrap_or(i32::MAX);
    debug_assert!(read <= most && sorted == 0, "read {read} rows to return {rows}, and sorted {sorted} times: {sql}");
}
