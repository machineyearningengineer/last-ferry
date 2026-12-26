//! What you removed from all your devices. It's a fact like any other, so it's never forgotten, and a device that was off
//! for years can't bring something back. Taking it back is a fact too.
use super::{
    Shelf,
    rows::{Series, WORK, Work},
    yours::Fact,
};
use crate::{R, gone::Moved};
use ferry_core::Print;
use rusqlite::{Row, params};
use std::{fs, io::ErrorKind, path::PathBuf};

/// The files of these pages may have to move, because somebody just removed them or brought them back. It's written down
/// together with the fact, so a pulled plug only makes it later.
const MOVES: &str = "move ";

/// One thing that was removed from all your devices.
pub(crate) struct Removal {
    /// Everything removed together has the same one, on every device.
    pub(crate) at: i64,
    pub(crate) same: Print,
    /// Its series, or nothing. Then its title.
    pub(crate) series: String,
    pub(crate) title: String,
}
impl Removal {
    fn read(r: &Row) -> rusqlite::Result<Removal> {
        let name: String = r.get(2)?;
        let (series, title) = name.split_once('\n').unwrap_or(("", &name));
        Ok(Removal { at: r.get(0)?, same: Print::from_bytes(r.get(1)?), series: series.into(), title: title.into() })
    }
}

impl Shelf {
    // Opening must work even while somebody holds the index for writing. Publish a fresh name beside it
    // before starting the worker. Other processes see it too, even if this one dies before the first batch.
    fn request(&self) -> PathBuf {
        self.db.at.with_extension("look")
    }
    pub(crate) fn request_look(&self) -> R<()> {
        let name = crate::owner::fresh()?;
        let at = self.request();
        let part = at.with_added_extension(&name);
        fs::write(&part, name)?;
        if let Err(e) = fs::rename(&part, at) {
            let _ = fs::remove_file(part);
            return Err(e.into());
        }
        Ok(())
    }
    pub(crate) fn requested(&self) -> R<Option<String>> {
        match fs::read_to_string(self.request()) {
            Ok(name) => Ok(Some(name)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Forget the files and clear their requests together, or retry the whole group after a crash.
    pub(crate) fn record_moves(&self, done: &[Moved]) -> R<()> {
        if done.is_empty() {
            return Ok(());
        }
        let change = self.begin()?;
        let looked = self.looked()?;
        let pending = self.requested()? != self.own("looked")? || (looked && !self.unsigned(1)?.is_empty());
        for m in done {
            // An undo or another removal may have arrived while the files were moving. Leave its request alone.
            if self.move_version(&m.same)? != m.version {
                continue;
            }
            for (at, was) in &m.files {
                // Somebody may already have indexed a replacement under the old name.
                if self.stamp(at)? == *was {
                    self.forget(at)?;
                }
            }
            // Even if one copy moved, another may still be waiting to be signed. For an empty move,
            // check again here in case signing finished between finding the files and this change.
            if (pending || m.files.is_empty())
                && self.removed(&m.same)?
                && (pending || !looked || self.like(&m.same)?.iter().any(|work| work.here()))
            {
                continue;
            }
            self.unset(&format!("{MOVES}{}", m.same))?;
        }
        change.commit()
    }

    /// Sync breaks ties at the same time by value. Include explicit undos too.
    pub(crate) fn move_version(&self, same: &Print) -> R<Option<(i64, String)>> {
        let sql = "select at, value from yours.fact where about = ? and what = 'gone' and spot = 0";
        self.db.one(sql, [same.as_bytes()], |r| Ok((r.get(0)?, r.get(1)?)))
    }

    pub(crate) fn removed(&self, same: &Print) -> R<bool> {
        Ok(self.said_of(same.as_bytes(), "gone")?.is_some())
    }
    /// Whether there's no need to list it: it's on the shelf, or you don't want it there.
    pub(crate) fn settled(&self, same: &Print) -> R<bool> {
        Ok(self.knows(same)? || self.removed(same)?)
    }
    /// Every work with these pages, whoever signed it and whether or not they're here.
    pub(crate) fn like(&self, same: &Print) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where same = ?"), [same.as_bytes()], Work::read)
    }
    pub(crate) fn all_in(&self, series: &Series) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where part = ? order by spot"), [series.id], Work::read)
    }
    /// Removes these from all your devices, or brings them back if there's nothing in `name`. Says when.
    pub(crate) fn say_gone(&self, all: &[(Print, String)]) -> R<i64> {
        let change = self.begin()?;
        let at = self.tick()?;
        for (same, name) in all {
            let end = (0..=name.len().min(500)).rev().find(|n| name.is_char_boundary(*n)).unwrap_or(0);
            let value = name.get(..end).unwrap_or_default().into();
            self.keep(&Fact { about: same.as_bytes().into(), what: "gone".into(), spot: 0, value, at })?;
            self.moves(same.as_bytes())?;
        }
        change.finish()?;
        Ok(at)
    }
    /// Everything that was removed since `after`, the latest first.
    pub(crate) fn removals(&self, after: i64, most: usize) -> R<Vec<Removal>> {
        let sql = "select at, about, value from yours.fact where what = 'gone' and value <> '' and at > ? and length(about) = 32
            order by at desc limit ?";
        self.db.all(sql, params![after, most as i64], Removal::read)
    }
    /// What was removed together.
    pub(crate) fn removal(&self, at: i64) -> R<Vec<Removal>> {
        let sql = "select at, about, value from yours.fact where what = 'gone' and value <> '' and at = ? and length(about) = 32";
        self.db.all(sql, [at], Removal::read)
    }
    pub(crate) fn removal_of(&self, same: &Print) -> R<Option<Removal>> {
        let sql =
            "select at, about, value from yours.fact where about = ? and what = 'gone' and spot = 0 and value <> ''";
        self.db.one(sql, [same.as_bytes()], Removal::read)
    }

    pub(super) fn moves(&self, same: &[u8]) -> R<()> {
        match <[u8; 32]>::try_from(same) {
            Ok(same) => self.set(&format!("{MOVES}{}", Print::from_bytes(same)), "1"),
            Err(_) => Ok(()),
        }
    }
    pub(crate) fn to_move(&self) -> R<Vec<Print>> {
        let sql = "select name from own where name > 'move ' and name < 'move!'";
        let names = self.db.all(sql, [], |r| r.get::<_, String>(0))?;
        Ok(names.iter().filter_map(|name| Print::read(name.strip_prefix(MOVES)?)).collect())
    }
    /// A file with pages you'd removed is here, and nobody has to move it. So you put it back yourself, and that counts.
    pub(super) fn put_back(&self, work: i64, same: &Print) -> R<()> {
        if !self.removed(same)? || self.own(&format!("{MOVES}{same}"))?.is_some() {
            return Ok(());
        }
        let here = self.db.one("select 1 from work where id = ? and away = 0", [work], |_| Ok(()))?.is_some();
        if here && self.files_of(work)?.iter().all(|at| at.exists()) {
            let (about, what) = (same.as_bytes().into(), "gone".into());
            self.keep(&Fact { about, what, spot: 0, value: String::new(), at: self.tick()? })?;
        }
        self.moves(same.as_bytes())
    }
}

#[cfg(test)]
#[test]
fn removing_a_series_orders_the_rest_once_per_group() {
    use super::{
        Stamp,
        tests::{Temp, holds},
    };
    let t = Temp::new();
    let root = t.0.join("shelf");
    std::fs::create_dir_all(root.join("Story")).unwrap();
    let shelf = Shelf::open(&t.0.join("home"), &root).unwrap();
    let change = shelf.begin().unwrap();
    for n in 0..131 {
        let path = root.join(format!("Story/Chapter {n}.cbz"));
        std::fs::write(&path, n.to_string()).unwrap();
        shelf.save(&path, Stamp::of(&path.metadata().unwrap()), &holds(&[n])).unwrap();
    }
    change.commit().unwrap();
    let all = shelf.works(&[], 130).unwrap();
    let mut gone = vec![];
    for w in all {
        let same = Print::of(w.title.as_bytes());
        shelf.recall(w.id, &same).unwrap();
        gone.push((same, w.title));
    }
    shelf.say_gone(&gone).unwrap();
    // Saving a page while the batch is pending must only visit device positions.
    shelf.set("me", "here").unwrap();
    shelf.now_at(gone[0].0.as_bytes(), 1, shelf.tick().unwrap()).unwrap();
    shelf.db.run("create temp table orders(n integer)", []).unwrap();
    shelf.db.run("create temp trigger ordered after update of stale on series when new.stale = 0 begin insert into orders values (new.works); end", []).unwrap();
    crate::gone::settle(&shelf).unwrap();
    assert_eq!(shelf.db.all("select n from orders order by rowid", [], |r| r.get::<_, i64>(0)).unwrap(), [3, 1]);
    assert!(shelf.to_move().unwrap().is_empty());
}
