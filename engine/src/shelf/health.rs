//! Which files are whole, which went bad, and which to read next.
use super::{R, Shelf, Stamp, bytes, path, same};
use ferry_core::Print;
use rusqlite::params;
use std::path::{Path, PathBuf};

impl Shelf {
    /// The files a page is in, without any that are known to be damaged or couldn't be read last time.
    pub(crate) fn holding(&self, print: &Print) -> R<Vec<PathBuf>> {
        let sql = "select path from page join file on file.id = page.file where print = ? and packed > 0 and hurt = 0
            and not exists(select 1 from own where name = 'doubt ' || file.id)";
        self.db.all(sql, [print.as_bytes()], |r| Ok(self.root.join(path(r, 0)?)))
    }
    /// Something is wrong with this file. It's forgotten when the file is next saved, or gone.
    pub(crate) fn hurt(&self, at: &Path, why: &str) -> R<()> {
        self.db.run("update file set trouble = ?, hurt = 1 where path = ?", params![why, bytes(self.short(at))])?;
        Ok(())
    }
    /// Whether the disk couldn't give all of this file last time. What was known stays, but nobody else may count on it.
    /// Kept apart from `hurt`, because the file may be fine.
    pub(crate) fn doubt(&self, at: &Path, yes: bool) -> R<()> {
        let sql = if yes {
            "insert or replace into own select 'doubt ' || id, 1 from file where path = ?"
        } else {
            "delete from own where name = (select 'doubt ' || id from file where path = ?)"
        };
        self.db.run(sql, [bytes(self.short(at))]).map(drop)
    }
    /// Files that went bad and can be mended.
    pub(crate) fn hurts(&self) -> R<Vec<PathBuf>> {
        self.db.all("select path from file where hurt = 1 order by path", [], |r| Ok(self.root.join(path(r, 0)?)))
    }
    /// Every signed list this file's chapter is known by. The same pages can be signed by several people.
    pub(crate) fn releases_in(&self, at: &Path) -> R<Vec<Print>> {
        let mut all: Vec<Print> = self.seal_in(at)?.iter().map(|raw| Print::of(raw)).collect();
        let sql = "select work from file where path = ? and work is not null";
        let Some(work) = self.db.one(sql, [bytes(self.short(at))], |r| r.get(0))? else { return Ok(all) };
        let same = same(self.pages_of(work)?.iter().map(|page| page.print));
        all.extend(self.like(&same)?.into_iter().filter_map(|work| work.release));
        all.extend(self.twins(&same)?);
        Ok(all)
    }
    pub(crate) fn stamp(&self, at: &Path) -> R<Option<Stamp>> {
        let sql = "select size, changed, touched, inode from file where path = ?";
        self.db.one(sql, [bytes(self.short(at))], |r| Stamp::read(r, 0))
    }
    /// The next file that isn't known to be damaged, in the order they were first seen.
    pub(crate) fn after(&self, id: u64) -> R<Option<(u64, PathBuf, Stamp)>> {
        let sql =
            "select id, path, size, changed, touched, inode from file where id > ? and hurt = 0 order by id limit 1";
        self.db.one(sql, [id as i64], |r| {
            Ok((r.get::<_, i64>(0)? as u64, self.root.join(path(r, 1)?), Stamp::read(r, 2)?))
        })
    }
    pub(crate) fn troubles(&self) -> R<Vec<(PathBuf, String)>> {
        let sql = "select path, trouble from file where trouble <> '' order by path";
        self.db.all(sql, [], |r| Ok((path(r, 0)?.to_path_buf(), r.get(1)?)))
    }
}
