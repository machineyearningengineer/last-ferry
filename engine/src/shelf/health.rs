//! Which files are whole, which went bad, and which to read next.
use super::{R, Shelf, Stamp, bytes, path};
use rusqlite::params;
use std::path::{Path, PathBuf};

impl Shelf {
    /// Something is wrong with this file. It's forgotten when the file is next saved, or gone.
    pub(crate) fn hurt(&self, at: &Path, why: &str) -> R<()> {
        self.db.run("update file set trouble = ?, hurt = 1 where path = ?", params![why, bytes(self.short(at))])?;
        Ok(())
    }
    /// Files that went bad and can be mended.
    pub(crate) fn hurts(&self) -> R<Vec<PathBuf>> {
        self.db.all("select path from file where hurt = 1 order by path", [], |r| Ok(self.root.join(path(r, 0)?)))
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
