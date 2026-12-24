//! What you removed from all your devices. It's a fact like any other, so it's never forgotten, and a device that was off
//! for years can't bring something back. Taking it back is a fact too.
use super::{
    Shelf,
    rows::{Series, WORK, Work},
    yours::Fact,
};
use crate::R;
use ferry_core::Print;
use rusqlite::{Row, params};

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
        self.begin()?;
        let say = || {
            let at = self.tick()?;
            for (same, name) in all {
                let end = (0..=name.len().min(500)).rev().find(|n| name.is_char_boundary(*n)).unwrap_or(0);
                let value = name.get(..end).unwrap_or_default().into();
                self.keep(&Fact { about: same.as_bytes().into(), what: "gone".into(), spot: 0, value, at })?;
                self.moves(same.as_bytes())?;
            }
            Ok(at)
        };
        let at = say();
        self.db.run(if at.is_ok() { "commit" } else { "rollback" }, [])?;
        at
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
    pub(crate) fn moved(&self, same: &Print) -> R<()> {
        self.unset(&format!("{MOVES}{same}"))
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
