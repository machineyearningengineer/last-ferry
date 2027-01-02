//! The only way to the database. Every question has to do work in proportion to its answer, and this is where that's checked.
mod reading;
pub(super) mod settle;
use super::rows::Stamp;
use crate::{R, disk};
use ferry_core::Print;
use rusqlite::{Connection, Params, Row, Statement, StatementStatus};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// SQLite normally backs off to a tenth of a second. A reader would miss the gaps between imports.
const RETRY: Duration = Duration::from_millis(2);
pub(crate) const GAP: Duration = RETRY.saturating_mul(3);

fn retry() -> impl FnMut(i32) -> bool {
    let mut since = Instant::now();
    move |tries| {
        if tries == 0 {
            since = Instant::now();
        }
        if since.elapsed() >= settle::patience() {
            return false;
        }
        std::thread::sleep(RETRY);
        true
    }
}

const SCHEMA: &str = include_str!("schema.sql");
const YOURS: &str = include_str!("yours.sql");
/// The first test versions kept each kind of fact in a table of its own. Those are read once and left alone.
const BEFORE: &str = "insert into yours.fact select work, 'place', 0, page, seen from yours.place;
    insert into yours.fact select work, 'done', 0, 1, seen from yours.place where done;
    insert into yours.fact select work, 'mark', page, 1, seen from yours.mark;";

/// Names the shape of the index, so two versions of Ferry never open each other's. Change the schema and this changes.
pub(super) fn shape() -> String {
    let words = SCHEMA.lines().filter_map(|l| l.split("--").next()).flat_map(str::split_whitespace);
    let print = Print::of(words.collect::<Vec<_>>().join(" ").as_bytes()).to_string();
    print.chars().take(8).collect()
}

/// Opening the index takes about a millisecond, which is longer than most questions. So a program that answers many of
/// them keeps a few open. One that runs once doesn't: closing the index is what tidies it.
pub(super) struct Idle(Mutex<Option<Vec<(PathBuf, Same, Connection)>>>);
pub(super) static IDLE: Idle = Idle::none();
/// More than this at once is rare, and each holds a few files open.
const FEW: usize = 4;

/// Which two files these are. If somebody throws the index away while it's open, the new one is a different file.
type Same = [Option<i64>; 2];
fn files(at: &Path) -> Same {
    [at.to_path_buf(), at.with_file_name("yours.db")].map(|at| Some(Stamp::of(&fs::metadata(at).ok()?).inode))
}
impl Idle {
    pub(super) const fn none() -> Idle {
        Idle(Mutex::new(None))
    }
    /// Whether to keep indexes open between questions.
    pub(super) fn keep(&self, yes: bool) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *all = yes.then(|| all.take().unwrap_or_default());
    }
    /// Closes the ones in this folder, which is about to go.
    pub(super) fn close(&self, dir: &Path) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter_mut().for_each(|all| all.retain(|(at, ..)| !at.starts_with(dir)));
    }
    fn take(&self, at: &Path, now: Same) -> Option<Connection> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all = all.as_mut()?;
        all.retain(|(was, same, _)| was != at || *same == now);
        let n = all.iter().position(|(was, ..)| was == at)?;
        Some(all.swap_remove(n).2)
    }
    fn give(&self, at: PathBuf, same: Same, db: Connection) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(all) = all.as_mut().filter(|all| all.len() < FEW) {
            all.push((at, same, db));
        }
    }
}

pub(super) struct Db {
    /// Always there, until it's given back.
    db: Option<Connection>,
    pub(super) at: PathBuf,
    same: Same,
    idle: &'static Idle,
}
impl Drop for Db {
    fn drop(&mut self) {
        // Half a change is never kept. Closing it takes that back.
        if let Some(db) = self.db.take().filter(Connection::is_autocommit) {
            self.idle.give(std::mem::take(&mut self.at), self.same, db);
        }
    }
}

impl super::Shelf {
    /// Scans and publishers take turns across processes, without holding the SQLite writer between batches.
    pub(crate) fn scan_turn(&self) -> R<fs::File> {
        let at = &self.db.at;
        disk::turn(at.parent().unwrap_or(at), &format!("scan-{}", self.folder()))
    }
}

impl Db {
    /// The index at this place, and whether it had to be opened.
    pub(super) fn open(at: &Path, idle: &'static Idle) -> R<(Db, bool)> {
        let kept = idle.take(at, files(at));
        let new = kept.is_none();
        let db = Some(kept.map_or_else(|| Db::fresh(at), Ok)?);
        Ok((Db { db, at: at.to_path_buf(), same: files(at), idle }, new))
    }
    fn it(&self) -> R<&Connection> {
        self.db.as_ref().ok_or_else(|| "the index is closed".into())
    }
    /// One program at a time, so two that start together don't both make the same tables. SQLite's own lock isn't enough: it
    /// can't be held while the way of writing is changed, and a long scan would keep everybody else waiting for it.
    fn fresh(at: &Path) -> R<Connection> {
        let _turn = disk::turn(at.parent().unwrap_or(at), "index")?;
        disk::only_yours(at)?;
        let mut db = Connection::open(at)?;
        db.busy_handler(Some(retry()))?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "synchronous", "normal")?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.set_prepared_statement_cache_capacity(64);
        let new: bool = db.query_row("select count(*) = 0 from sqlite_schema", [], |r| r.get(0))?;
        if new {
            db.execute_batch(&format!("begin immediate; {} commit", SCHEMA))?;
        }
        // Keep the same schema fingerprint so existing shelves gain the index without a rescan.
        db.execute("create index if not exists work_rtl on work(part) where leftward or lang = 'ja'", [])?;
        reading::upgrade(&mut db)?;
        super::jackets::upgrade(&mut db)?;
        super::names::letters::upgrade(&mut db)?;
        disk::only_yours(&at.with_file_name("yours.db"))?;
        db.execute("attach ? as yours", [at.with_file_name("yours.db").to_string_lossy()])?;
        // SQLite's stronger Apple flush is connection-wide, including the attached reading history.
        #[cfg(target_vendor = "apple")]
        db.pragma_update(None, "fullfsync", true)?;
        db.pragma_update(Some("yours"), "journal_mode", "wal")?;
        // Somebody's place in a book can't be fetched again, so this waits for the disk.
        db.pragma_update(Some("yours"), "synchronous", "full")?;
        // What you forget is written over, not only marked as free.
        db.pragma_update(Some("yours"), "secure_delete", true)?;
        let has = |table: &str| -> rusqlite::Result<bool> {
            db.query_row("select exists(select 1 from yours.sqlite_schema where name = ?)", [table], |r| r.get(0))
        };
        if !has("fact")? {
            let before = if has("mark")? { BEFORE } else { "" };
            db.execute_batch(&format!("begin immediate; {YOURS} {before} commit"))?;
        }
        // These came later than that table. The rule in yours.sql is about all of them: only ever add.
        db.execute_batch(
            "create table if not exists yours.choice(shelf text not null, name text not null, value text not null, \
             primary key(shelf, name)) without rowid;
             create table if not exists yours.checkpoint(shelf text not null, window integer not null check(window between 1 and 32),
             revision integer not null, record blob, previous blob, primary key(shelf, window)) without rowid;
             create table if not exists yours.listed(shelf text not null, who text not null, scope text not null, release blob not null,
             primary key(shelf, who, scope, release)) without rowid;
             create table if not exists yours.theirs(shelf text not null, who text not null, same blob not null, \
             primary key(shelf, who, same)) without rowid;",
        )?;
        db.execute_batch(super::stats::TABLES)?;
        db.execute("create index if not exists yours.listed_release on listed(shelf, who, release, scope)", [])?;
        db.execute("create index if not exists yours.theirs_same on theirs(shelf, same, who)", [])?;
        super::yours::INDEXES.iter().try_for_each(|sql| db.execute(sql, []).map(drop))?;
        db.execute("create index if not exists yours.fact_gone on fact(at) where what = 'gone' and value <> ''", [])?;
        // Which trackers a comic says it's on, and what you remember by them.
        db.execute_batch(
            "create table if not exists web(work integer not null references work on delete cascade, link text not null,
             primary key(work, link)) without rowid;
             create index if not exists yours.fact_link on fact(value) where what = 'link'",
        )?;
        db.execute("create index if not exists yours.fact_now on fact(at) where what = 'now'", [])?;
        for (name, on) in [("private_by", "private"), ("fact_is", "is"), ("fact_joined", "joined")] {
            db.execute(&format!("create index if not exists yours.{name} on fact(spot) where what = '{on}'"), [])?;
        }
        for what in ["entry", "pile", "view"] {
            db.execute(
                &format!("create index if not exists yours.fact_{what} on fact(about) where what = '{what}'"),
                [],
            )?;
        }
        // A scan makes many small temporary tables. Let SQLite spill large index builds to disk before switching.
        db.pragma_update(None, "temp_store", "memory")?;
        Ok(db)
    }
    pub(super) fn all<T>(&self, sql: &str, with: impl Params, read: impl Fn(&Row) -> rusqlite::Result<T>) -> R<Vec<T>> {
        let mut out = Vec::new();
        self.each(sql, with, |row| {
            out.push(read(row)?);
            Ok(())
        })?;
        Ok(out)
    }
    /// Visit rows as they arrive, without keeping a copy of every one.
    pub(super) fn each(
        &self,
        sql: &str,
        with: impl Params,
        mut visit: impl FnMut(&Row) -> rusqlite::Result<()>,
    ) -> R<()> {
        let mut ask = self.it()?.prepare_cached(sql)?;
        let mut count = 0;
        {
            let mut rows = ask.query(with)?;
            while let Some(row) = rows.next()? {
                visit(row)?;
                count += 1;
            }
        }
        fair(&ask, sql, count);
        Ok(())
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
        let mut ask = self.it()?.prepare_cached(sql)?;
        let changed = ask.execute(with)?;
        fair(&ask, sql, changed);
        Ok(changed)
    }
    /// Existing imports predate the start time. Like the indexes in fresh(), building this
    /// once on the first new approval may sort old rows. Ordinary reads still use fair().
    pub(super) fn index_mihon_receipts(&self) -> R<()> {
        self.it()?.execute(
            "create index if not exists yours.mihon_recent on mihon_job(
                shelf, json_extract(receipt,'$.started') desc, operation)",
            [],
        )?;
        Ok(())
    }
    /// Writes both files out again somewhere else, as they are at this moment, even while others are writing.
    pub(super) fn copy(&self, to: &Path) -> R<()> {
        for (sql, to) in [("vacuum main into ?", to), ("vacuum yours into ?", &to.with_file_name("yours.db"))] {
            self.it()?.execute(sql, [to.to_string_lossy()])?;
        }
        // How long you read for stays where it was counted. Nothing has opened this copy yet, so no log of it is left either.
        let copy = Connection::open(to.with_file_name("yours.db"))?;
        copy.pragma_update(None, "journal_mode", "memory")?;
        copy.pragma_update(None, "secure_delete", true)?;
        copy.execute_batch("begin; delete from spent; delete from counting; commit")?;
        Ok(())
    }
    /// Takes back a change that isn't finished. If there's none, or the disk took it back already, there's nothing to do.
    pub(super) fn undo(&self) {
        if let Some(db) = self.db.as_ref().filter(|db| !db.is_autocommit()) {
            let _ = db.execute_batch("rollback");
        }
    }
    pub(super) fn last_id(&self) -> i64 {
        self.db.as_ref().map_or(0, Connection::last_insert_rowid)
    }
}

/// Reading rows and throwing them away, or sorting them by hand, means an index is missing. Tests stop here when it happens.
fn fair(ask: &Statement, sql: &str, rows: usize) {
    #[cfg(test)]
    performance::count(ask, rows);
    let (read, sorted) = (ask.reset_status(StatementStatus::FullscanStep), ask.reset_status(StatementStatus::Sort));
    let most = i32::try_from(rows * 2 + 50).unwrap_or(i32::MAX);
    debug_assert!(read <= most && sorted == 0, "read {read} rows to return {rows}, and sorted {sorted} times: {sql}");
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;

    #[test]
    fn an_existing_shelf_gains_the_direction_index_in_place() -> R<()> {
        use crate::shelf::{
            Shelf,
            tests::{Temp, holds, stamp},
        };
        let home = Temp::new();
        let root = Path::new("/comics");
        let shelf = Shelf::open(&home.0, root)?;
        shelf.db.it()?.execute_batch("drop index work_rtl")?;
        let change = shelf.begin()?;
        shelf.save(&root.join("Story/1.cbz"), stamp(1), &holds(&[1, 2]))?;
        change.commit()?;
        let book = shelf.works(&[], 1)?.remove(0);
        shelf.db.run("update work set leftward = 1 where id = ?", [book.id])?;
        let pages = shelf.pages_of(book.id)?;
        shelf.recall(book.id, &crate::shelf::same(pages.iter().map(|p| p.print)))?;
        let book = shelf.works(&[], 1)?.remove(0);
        shelf.mark(&book, 2, false)?;
        drop(shelf);

        let shelf = Shelf::open(&home.0, root)?;
        let sql = "select id from work indexed by work_rtl where leftward or lang = 'ja'";
        assert_eq!(shelf.db.all(sql, [], |r| r.get::<_, i64>(0))?, [book.id]);
        assert_eq!(shelf.marks_in(&book)?, [2]);
        Ok(())
    }

    /// What Ferry asked of `yours.db` on 2 January 2027, when the Mac app learned to go back to the version before. Add what
    /// later versions ask. Never change or remove one, because somebody's old version still says it.
    const ONCE: &[&str] = &[
        "insert into yours.fact(about, what, spot, value, at) values(x'01', 'place', 0, '3', 5)
            on conflict do update set value = excluded.value, at = excluded.at where (excluded.at, excluded.value) > (at, value)",
        "insert or ignore into yours.fact(about, what, spot, value, at) select x'02', 'is', spot, value, at from yours.fact",
        "insert or replace into yours.choice values('s', 'paper', 'black')",
        "insert into yours.choice(shelf, name, value) values('', 'private', 1) on conflict do update set value = value + 1",
        "insert or ignore into yours.checkpoint(shelf,window,revision,record) values('s',1,1,x'00')",
        "update yours.checkpoint set revision=2, previous=case when 1 is null then null else record end,
            record=x'01' where shelf='s' and window=1 and revision=1",
        "insert or ignore into yours.listed values('s','w','all',x'03')",
        "insert into yours.theirs values('s', 'w', x'04')",
        "insert or ignore into yours.mihon_job values('job','s','{}',null)",
        "insert into yours.mihon_item values('job',0,'{}')",
        "update yours.mihon_job set receipt = '{}', expires = unixepoch() where operation = 'job' and shelf = 's'",
        "create index if not exists yours.fact_at on fact(at)",
        "create index if not exists yours.listed_release on listed(shelf, who, release, scope)",
        "create index if not exists yours.theirs_same on theirs(shelf, same, who)",
        "create index if not exists yours.mihon_recent on mihon_job(shelf, json_extract(receipt,'$.started') desc, operation)",
    ];

    #[test]
    fn an_older_ferry_can_still_use_this() -> R<()> {
        let home = crate::shelf::tests::Temp::new();
        let shelf = crate::shelf::Shelf::open(&home.0, Path::new("/comics"))?;
        // These two are only made when something is brought in.
        shelf.start_history("Mihon", "new", &mut [], 0)?;
        drop(shelf);
        let old = Connection::open_in_memory()?;
        old.execute("attach ? as yours", [home.0.join("yours.db").to_string_lossy()])?;
        for sql in ONCE {
            old.execute(sql, []).map_err(|e| format!("an older Ferry can’t do this any more: {sql}: {e}"))?;
        }
        for (table, all) in [
            ("fact", "about, what, spot, value, at"),
            ("choice", "shelf, name, value"),
            ("checkpoint", "shelf, window, revision, record, previous"),
            ("listed", "shelf, who, scope, release"),
            ("theirs", "shelf, who, same"),
            ("mihon_job", "operation, shelf, receipt, expires"),
            ("mihon_item", "operation, n, body"),
        ] {
            let sql = format!("select count(*) from (select {all} from yours.{table})");
            let n: i64 = old.query_row(&sql, [], |r| r.get(0)).map_err(|e| format!("{table}: {e}"))?;
            assert!(n > 0, "{table}");
        }
        Ok(())
    }

    #[test]
    fn only_temporary_work_stays_in_memory() -> R<()> {
        let dir = crate::shelf::tests::Temp::new();
        fs::create_dir_all(&dir.0)?;
        let db = Db::fresh(&dir.0.join("a.db"))?;
        let number = |sql| db.query_row(sql, [], |r| r.get::<_, i64>(0));
        assert_eq!(number("pragma temp_store")?, 2); // MEMORY
        assert_eq!(number("pragma main.synchronous")?, 1); // NORMAL
        assert_eq!(number("pragma yours.synchronous")?, 2); // FULL
        #[cfg(target_vendor = "apple")]
        assert_eq!(number("pragma yours.fullfsync")?, 1);
        for sql in ["pragma main.journal_mode", "pragma yours.journal_mode"] {
            assert_eq!(db.query_row(sql, [], |r| r.get::<_, String>(0))?, "wal");
        }
        Ok(())
    }

    #[test]
    fn an_index_kept_open_is_the_one_on_the_disk() {
        static MINE: Idle = Idle::none();
        let dir = std::env::temp_dir().join(format!("ferry-idle-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let open = || Db::open(&dir.join("a.db"), &MINE).unwrap();
        let set = |db: &Db, n: i64| db.run("insert or replace into own values('mine', ?)", [n.to_string()]).unwrap();
        let get = |db: &Db| db.one("select value from own where name = 'mine'", [], |r| r.get::<_, String>(0)).unwrap();
        assert!(open().1 && open().1, "nobody asked to keep it open");
        MINE.keep(true);
        assert!(open().1 && !open().1);
        set(&open().0, 1);
        let (half, _) = open();
        half.run("begin immediate", []).unwrap();
        set(&half, 2);
        drop(half);
        assert_eq!(get(&open().0).as_deref(), Some("1"), "half a change was kept");
        let ((one, _), (two, _)) = (open(), open());
        set(&one, 3);
        assert_eq!(get(&two).as_deref(), Some("3"));
        drop((one, two));
        for end in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(dir.join(format!("a.db{end}")));
        }
        let (db, new) = open();
        assert!(new && get(&db).is_none(), "the index was thrown away");
        MINE.keep(false);
        drop(db);
        assert!(MINE.0.lock().unwrap().is_none());
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
pub(super) mod performance;

#[cfg(test)]
mod signing;
