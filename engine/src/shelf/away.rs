//! Chapters that aren't here yet. Their signed lists are, so they have a place on the shelf like any other: you can find
//! them, open them and mark a page. Only the pages have to come.
use super::{
    Shelf, db, own,
    rows::{Away, Sealed, Series, WORK, Work, bytes, path},
};
use crate::R;
use ferry_core::{Print, PublicKey};
use rusqlite::params;
use std::path::{Path, PathBuf};

fn prints(rows: Vec<[u8; 32]>) -> Vec<Print> {
    rows.into_iter().map(Print::from_bytes).collect()
}
const HAD: &str =
    "insert or ignore into yours.choice(shelf, name, value) select ?1, 'came ' || lower(hex(same)), '1' from work";

/// What a chapter takes up, about as `copy::weight` counts it from its list.
const WEIGHT: &str = "bytes + pages * 160 + 4096";

/// What's listed here from one device and was never here, and that we can open.
#[derive(Default, Debug)]
pub(crate) struct Waits {
    pub(crate) works: u64,
    pub(crate) bytes: u64,
    pub(crate) biggest: u64,
}

impl Shelf {
    /// The shelf of a folder that isn't there now, if everything in it was known once. Its drive may be away.
    pub(crate) fn last(home: &Path, folder: &Path) -> R<Option<Shelf>> {
        let folder = std::path::absolute(folder)?;
        let here = |up: &Path| Some((up.canonicalize().ok()?, folder.strip_prefix(up).ok()?.to_path_buf()));
        let (Some((up, rest)), Ok(home)) = (folder.ancestors().find_map(here), home.canonicalize()) else {
            return Ok(None);
        };
        let root = up.join(rest);
        if !home.join(format!("{}-{}.db", own::called(&home, &root), db::shape())).exists() {
            return Ok(None);
        }
        let shelf = Shelf::open(&home, &root)?;
        Ok(shelf.own("known")?.map(|_| shelf))
    }
    /// Whether every page of this is on the disk.
    pub(crate) fn here(&self, release: &Print) -> R<bool> {
        let sql = "select 1 from work where release = ? and away = 0 limit 1";
        Ok(self.db.one(sql, [release.as_bytes()], |_| Ok(()))?.is_some())
    }
    /// Whether these same pages are here or listed, whoever signed them.
    pub(crate) fn knows(&self, same: &Print) -> R<bool> {
        Ok(self.db.one("select 1 from work where same = ? limit 1", [same.as_bytes()], |_| Ok(()))?.is_some())
    }
    /// These pages with somebody else's name on them, if they're here or listed. Signing a comic again doesn't make it
    /// another comic. From the same publisher it's a fix of what it's called.
    pub(crate) fn by_another(&self, same: &Print, by: PublicKey) -> R<Option<Work>> {
        let (by, all) = (Some(by.to_string()), self.like(same)?);
        Ok(all.into_iter().filter(|w| w.by != by).min_by_key(|w| !w.here()))
    }
    /// Writes down that these pages were here once. They're known by what's in them, because another device may have signed
    /// the same ones. Nothing happens for a chapter that's still coming.
    pub(super) fn was_here(&self, work: i64) -> R<()> {
        self.db
            .run(&format!("{HAD} where id = ?2 and away = 0 and same is not null"), params![self.folder(), work])
            .map(drop)
    }
    /// The same for everything that's here, once for a shelf that's older than this. It comes before a look at the folder,
    /// because that forgets what you deleted.
    pub(crate) fn all_were_here(&self) -> R<()> {
        if self.own("came all")?.is_none() {
            // `id > 0` is all of them, and says that reading each row is meant.
            self.db.run(&format!("{HAD} where id > 0 and away = 0 and same is not null"), [self.folder()])?;
            self.set("came all", "1")?;
        }
        Ok(())
    }
    /// As an older Ferry left it, for the tests. Says how many were written down.
    #[cfg(test)]
    pub(crate) fn never_wrote(&self) -> R<usize> {
        self.db.run("delete from yours.choice where name glob 'came *'", [])
    }
    /// One that's still coming, and that nobody wants to come by itself again.
    pub(crate) fn had(&self, release: &Print) -> R<()> {
        let sql = format!("{HAD} where release = ?2 and same is not null");
        self.db.run(&sql, params![self.folder(), release.as_bytes()]).map(drop)
    }
    /// Whether the pages of this one were ever here.
    pub(crate) fn came_once(&self, release: &Print) -> R<bool> {
        let sql = "select 1 from work join yours.choice on choice.shelf = ? and choice.name = 'came ' || lower(hex(same)) where release = ?";
        Ok(self.db.one(sql, params![self.folder(), release.as_bytes()], |_| Ok(()))?.is_some())
    }
    /// How much would come by itself from whoever has this key. It asks the index, because there can be thousands of lists.
    pub(crate) fn waits(&self, source: &str) -> R<Waits> {
        let sql = format!(
            "select count(*), cast(total(need) as integer), coalesce(max(need), 0) from (select {WEIGHT} as need from work
             where away = 2 and away > 0 and source = ?1
             and not exists (select 1 from yours.choice where shelf = ?2 and name = 'came ' || lower(hex(work.same)))
             and not exists (select 1 from file join page on page.file = file.id where file.work = work.id
               and page.kind not in ('image/avif', 'image/webp', 'image/png', 'image/jpeg')))"
        );
        let n = |r: &rusqlite::Row, i| r.get::<_, i64>(i).map(i64::unsigned_abs);
        let read = |r: &rusqlite::Row| Ok(Waits { works: n(r, 0)?, bytes: n(r, 1)?, biggest: n(r, 2)? });
        Ok(self.db.one(&sql, [source, self.folder()], read)?.unwrap_or_default())
    }
    /// How much is on its way already.
    pub(crate) fn on_its_way(&self) -> R<u64> {
        let sql = format!("select cast(total({WEIGHT}) as integer) from work where away = 1 and away > 0");
        Ok(self.db.one(&sql, [], |r| r.get::<_, i64>(0))?.map_or(0, i64::unsigned_abs))
    }
    // Both lists repeat the condition on work_away so SQLite can use that index for each value.
    /// What's on its way, in the order it was listed.
    pub(crate) fn coming(&self) -> R<Vec<Print>> {
        let sql = "select release from work where away = 1 and away > 0 order by id";
        self.db.all(sql, [], |r| r.get(0)).map(prints)
    }
    /// What comes when you open it.
    pub(crate) fn asleep(&self) -> R<Vec<Print>> {
        let sql = "select release from work where away = 2 and away > 0 order by id";
        self.db.all(sql, [], |r| r.get(0)).map(prints)
    }
    /// The ones asleep in a series.
    pub(crate) fn asleep_in(&self, series: &Series) -> R<Vec<Print>> {
        let sql = "select release from work where part = ? and away = 2 order by spot";
        self.db.all(sql, [series.id], |r| r.get(0)).map(prints)
    }
    /// The files a work is in. A folder of loose pictures has many.
    pub(crate) fn files_of(&self, work: i64) -> R<Vec<PathBuf>> {
        self.db.all("select path from file where work = ? order by spot", [work], |r| Ok(self.root.join(path(r, 0)?)))
    }
    /// Something left the shelf, so look at everybody's whole list next time. Another of your devices may still have it.
    pub(crate) fn unfollow(&self) -> R<()> {
        self.db.run("delete from own where name > 'follow ' and name < 'follow!'", []).map(drop)
    }
    /// A cover retry is only for a chapter still waiting to be opened.
    pub(crate) fn remote_series(&self, release: &Print) -> R<Option<i64>> {
        self.db.one("select part from work where release = ? and away = 2", [release.as_bytes()], |r| r.get(0))
    }
    /// The first work in a series, which is the one its cover comes from.
    pub(crate) fn first_in(&self, series: i64) -> R<Option<Work>> {
        self.db.one(&format!("{WORK} where part = ? order by spot limit 1"), [series], Work::read)
    }
    /// The ones asleep with exactly these pages. They're here after all, under another name.
    pub(crate) fn asleep_like(&self, same: &Print) -> R<Vec<Print>> {
        let sql = "select release from work where same = ? and away = 2";
        self.db.all(sql, [same.as_bytes()], |r| r.get(0)).map(prints)
    }
    pub(crate) fn wake(&self, release: &Print) -> R<()> {
        self.db.run("update work set away = 1 where release = ? and away = 2", [release.as_bytes()]).map(drop)
    }
    /// Only its list is wanted again.
    pub(crate) fn sleep(&self, release: &Print) -> R<()> {
        self.db.run("update work set away = 2 where release = ? and away = 1", [release.as_bytes()]).map(drop)
    }
    /// One screen of what's really here, for people who look at your shelf.
    pub(crate) fn shared(&self, spot: &[u8], most: usize) -> R<Vec<Work>> {
        let sql = format!("{WORK} where spot > ? and release is not null and away = 0 order by spot limit ?");
        self.db.all(&sql, params![spot, most as i64], Work::read)
    }

    /// Where its file will go. If something else has that name, it gets a number, the same as the file will.
    pub(super) fn free(&self, away: &Away, sealed: Option<&Sealed>) -> R<PathBuf> {
        let mine = sealed.map(|s| *Print::of(&s.raw).as_bytes());
        for n in 1.. {
            let to = if n == 1 { away.lands.clone() } else { numbered(&away.lands, n) };
            let sql = "select release from work where place = ?";
            match self.db.one(sql, [bytes(&to)], |r| r.get::<_, Option<[u8; 32]>>(0))? {
                Some(other) if other != mine => {}
                _ => return Ok(to),
            }
        }
        Ok(away.lands.clone())
    }
    /// The file for a chapter we only had the list of. It's still the same work, so nothing that points at it moves.
    pub(super) fn came(&self, release: &Print, to: &Path) -> R<Option<i64>> {
        let sql = "select file.id, work.id from work join file on file.work = work.id where release = ? and away > 0";
        let Some((file, work)) =
            self.db.one(sql, [release.as_bytes()], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        else {
            return Ok(None);
        };
        self.db.run("delete from file where id = ?", [file])?;
        // Somebody may have put it in another folder themselves. Then it's a new work there.
        let sql = "select place from work where id = ?";
        let was: Option<Vec<u8>> = self.db.one(sql, [work], |r| r.get(0))?;
        let folder =
            |place: &[u8]| place.iter().rposition(|b| *b == b'/').and_then(|n| place.get(..n)).map(<[u8]>::to_vec);
        if was.is_some_and(|was| folder(&was) == folder(bytes(to))) {
            self.db.run("update work set place = ? where id = ?", params![bytes(to), work])?;
        }
        Ok(Some(work))
    }
}
/// `Chapter 1 (2).cbz`.
pub(crate) fn numbered(to: &Path, n: usize) -> PathBuf {
    let name = to.file_stem().unwrap_or_default().to_string_lossy();
    let kind = to.extension().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!("{name} ({n}).{kind}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::tests::{Temp, holds, stamp};

    #[test]
    fn unfollow_forgets_pending_covers_without_reading_unrelated_marks() -> R<()> {
        let t = Temp::new();
        let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
        for n in 0..100 {
            shelf.set(&format!("same {n}"), "here")?;
        }
        shelf.set("follow ann", "list\nmissing")?;
        shelf.set("follow ben", "list")?;
        shelf.unfollow()?;
        assert!(shelf.own("follow ann")?.is_none());
        assert!(shelf.own("follow ben")?.is_none());
        assert_eq!(shelf.own("same 99")?.as_deref(), Some("here"));
        Ok(())
    }

    #[test]
    fn waiting_lists_skip_whats_here_and_keep_listing_order() -> R<()> {
        let t = Temp::new();
        let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
        let change = shelf.begin()?;
        for n in 0..100 {
            let path = format!("/comics/Chapter {n}.cbz");
            shelf.save(Path::new(&path), stamp(n.into()), &holds(&[n]))?;
        }
        change.commit()?;

        // db::fair catches a scan even when there's nothing to return.
        assert!(shelf.coming()?.is_empty());
        assert!(shelf.asleep()?.is_empty());
        let mut works = shelf.works(&[], 4)?;
        works.sort_by_key(|w| w.id);
        let [a, b, c, d] = [1, 2, 3, 4].map(|n| Print::of(&[n]));
        let sql = "update work set away = ?, release = ? where id = ?";
        for (work, (away, byte)) in works.iter().zip([(2, 1), (1, 2), (2, 3), (1, 4)]).rev() {
            let release = shelf.keep_release(Some(&[byte]))?;
            shelf.db.run(sql, params![away, release, work.id])?;
        }
        assert_eq!(shelf.coming()?, [b, d]);
        assert_eq!(shelf.asleep()?, [a, c]);
        assert!(shelf.remote_series(&a)?.is_some());
        assert!(shelf.remote_series(&b)?.is_none());
        shelf.wake(&a)?;
        assert_eq!(shelf.coming()?, [a, b, d]);
        assert_eq!(shelf.asleep()?, [c]);
        assert!(shelf.remote_series(&a)?.is_none());
        Ok(())
    }
}
