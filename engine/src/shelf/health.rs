//! Which files are whole, which went bad, and which to read next.
use super::{FOUND, Found, R, Shelf, Stamp, bytes, path, same};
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
    pub(crate) fn stamps(&self) -> R<std::collections::HashMap<PathBuf, Stamp>> {
        let sql = "select path, size, changed, touched, inode from file";
        Ok(self.db.all(sql, [], |r| Ok((self.root.join(path(r, 0)?), Stamp::read(r, 1)?)))?.into_iter().collect())
    }
    /// The pages in one file.
    pub(crate) fn pages(&self, at: &Path) -> R<Vec<Found>> {
        let sql =
            format!("select {FOUND} from file join page on page.file = file.id where file.path = ? order by page.spot");
        self.db.all(&sql, [bytes(self.short(at))], |r| Found::read(r, 0))
    }
    /// The pages of one work, in reading order.
    pub(crate) fn pages_of(&self, work: i64) -> R<Vec<Found>> {
        let sql = format!(
            "select {FOUND} from file join page on page.file = file.id where file.work = ? order by file.spot, file.id, page.spot"
        );
        self.db.all(&sql, [work], |r| Found::read(r, 0))
    }
    /// The file row, and the two columns that aren't part of a page's contents. Spots are unique within a file.
    pub(super) fn unchanged(&self, path: &Path, stamp: Stamp, pages: usize) -> R<bool> {
        let sql = "select f.size, f.changed, f.touched, f.inode from file f join work w on w.id = f.work
                   join series s on s.id = w.part where f.path = ? and f.hurt = 0 and f.trouble = '' and s.came >= f.changed
                   and not exists(select 1 from page p where p.file = f.id and (p.work <> f.work or p.spot < 0 or p.spot >= ?))";
        Ok(self.db.one(sql, params![bytes(path), pages as i64], |r| Stamp::read(r, 0))? == Some(stamp))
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

#[cfg(test)]
mod tests {
    use super::super::tests::{Temp, holds, stamp};
    use super::*;

    #[test]
    fn rereading_a_comic_keeps_only_matching_rows() {
        let t = Temp::new();
        let at = Path::new("/comics/One.cbz");
        let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
        let change = shelf.begin().unwrap();
        let mut comic = holds(&[1, 2]);
        shelf.save(at, stamp(1), &comic).unwrap();
        for (name, event) in [("rewrite", "update on file"), ("remove_page", "delete on page")] {
            let sql = format!("create temp trigger {name} before {event} begin select raise(abort, 'rewritten'); end");
            shelf.db.run(&sql, []).unwrap();
        }
        shelf.save(at, stamp(1), &comic).unwrap();
        // ComicInfo can change without changing a page or even the stamp.
        comic.about.as_mut().unwrap().blurb = "A different story".into();
        shelf.save(at, stamp(1), &comic).unwrap();
        let blurb: Option<String> = shelf.db.one("select blurb from work", [], |r| r.get(0)).unwrap();
        assert_eq!(blurb.as_deref(), Some("A different story"));
        for name in ["rewrite", "remove_page"] {
            shelf.db.run(&format!("drop trigger {name}"), []).unwrap();
        }
        // The same prints don't mean the pages are in the same place in the archive.
        comic.pages[0].start += 1;
        shelf.save(at, stamp(1), &comic).unwrap();
        assert_eq!(shelf.pages(at).unwrap(), comic.pages);
        shelf.hurt(at, "bad read").unwrap();
        shelf.save(at, stamp(1), &comic).unwrap();
        assert!(shelf.hurts().unwrap().is_empty() && shelf.troubles().unwrap().is_empty());
        shelf.save(at, stamp(2), &comic).unwrap();
        assert_eq!(shelf.stamp(at).unwrap(), Some(stamp(2)));
        change.commit().unwrap();
    }
}
