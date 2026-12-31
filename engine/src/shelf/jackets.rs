//! A picture that's called a cover and sits beside chapters is what their series looks like. It isn't a chapter.
//!
//! In a folder with other pictures it's one of the pages. On its own in a folder it's still a chapter, because there's
//! nothing for it to be the cover of.
use super::{Fact, Shelf, bytes, liked, path};
use crate::{R, chapter, order, scan};
use rusqlite::{Connection, params};
use std::{
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

/// A folder with more loose pictures than this has pages in it.
const FEW: i64 = 9;

fn named(at: &Path) -> bool {
    at.file_name().is_some_and(|name| chapter::jacket(&name.to_string_lossy()))
}
/// Everything under a folder sorts from its place up to here.
fn end(place: &[u8]) -> Vec<u8> {
    [place, &[u8::MAX]].concat()
}

/// Shelves from before this keep their index. Each series that could have one is put in order again, once.
pub(super) fn upgrade(db: &mut Connection) -> R<()> {
    let has = "select exists(select 1 from sqlite_schema where name = 'jacket')";
    if db.query_row(has, [], |r| r.get::<_, bool>(0))? {
        return Ok(());
    }
    db.execute_batch(&format!(
        "begin immediate;
         create table jacket(
           file integer primary key references file on delete cascade,
           place blob not null, -- the folder it's in, like a series'
           spot blob not null
         );
         create index jacket_place on jacket(place, spot);
         update series set stale = 1 where id in (select part from work where pages <= {FEW} and substr(place, -1) = x'2f')
           or place in (select place from work where pages <= {FEW} and substr(place, -1) = x'2f');
         insert or replace into own select 'dress', '1' where exists(select 1 from work);
         commit"
    ))?;
    Ok(())
}

impl Shelf {
    /// After an update there are series to put in order. That can't wait for the next comic to come.
    pub(super) fn catch_up(&self) -> R<()> {
        if self.own("dress")?.is_none() {
            return Ok(());
        }
        let change = self.begin()?;
        self.db.run("delete from own where name = 'dress'", [])?;
        change.commit()
    }
    /// The folder this picture is the cover of, if that's what it is.
    pub(super) fn jacket_of(&self, short: &Path) -> R<Option<Vec<u8>>> {
        let Some(folder) =
            short.parent().filter(|p| !p.as_os_str().is_empty() && !scan::archive(short) && named(short))
        else {
            return Ok(None);
        };
        let (mut chapters, mut pages) = (false, false);
        for e in fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten() {
            let (at, hidden) = (PathBuf::from(e.file_name()), e.file_name().as_bytes().starts_with(b"."));
            if !hidden && scan::holds_pages(&at) && e.file_type().is_ok_and(|kind| kind.is_file()) {
                chapters |= scan::archive(&at);
                pages |= !scan::archive(&at) && !named(&at);
            }
        }
        let place = [bytes(folder), b"/"].concat();
        Ok((!pages && (chapters || self.under(&place)?)).then_some(place))
    }
    /// Whether there's a chapter in this folder, or further in.
    fn under(&self, place: &[u8]) -> R<bool> {
        let sql = "select 1 from work where place > ? and place < ? limit 1";
        Ok(self.db.one(sql, params![place, end(place)], |_| Ok(()))?.is_some())
    }
    pub(super) fn is_jacket(&self, file: i64, short: &Path, place: Option<&[u8]>) -> R<()> {
        let Some(place) = place else {
            return self.db.run("delete from jacket where file = ?", [file]).map(drop);
        };
        let name = short.file_name().unwrap_or_default().to_string_lossy();
        // "cover.jpg" goes before "volume 1 cover.jpg".
        let plain = name.rsplit_once('.').is_some_and(|(stem, _)| stem.eq_ignore_ascii_case("cover"));
        let spot = [&[u8::from(!plain)][..], &order::key(&name)].concat();
        self.db.run("insert or replace into jacket values(?, ?, ?)", params![file, place, spot]).map(drop)
    }
    /// A page came to a folder whose only pictures were covers. Now they're its pages too, so they're read again.
    pub(super) fn undress(&self, short: &Path) -> R<()> {
        if scan::archive(short) || named(short) {
            return Ok(());
        }
        let place = [short.parent().map_or(&[][..], bytes), b"/"].concat();
        self.db
            .run("update file set changed = -1 where id in (select file from jacket where place = ?)", [place])
            .map(drop)
    }
    /// Takes covers out of the chapters of every series that changed. Chapters can come after their cover did.
    pub(super) fn dress(&self) -> R<()> {
        let places = self.db.all("select place from series where stale = 1", [], |r| r.get::<_, Vec<u8>>(0))?;
        for place in places.iter().filter(|place| place.len() > 1 && place.ends_with(b"/")) {
            let sql = "select id, part, place, same from work where place >= ? and place < ? and away = 0
                and pages between 1 and ? and substr(place, -1) = x'2f'";
            type Lone = (i64, i64, Vec<u8>, Option<Vec<u8>>);
            let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
            let all: Vec<Lone> = self.db.all(sql, params![place, end(place), FEW], read)?;
            for (id, part, place, same) in all {
                let read = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, path(r, 1)?.to_path_buf()));
                let files = self.db.all("select id, path from file where work = ? order by spot", [id], read)?;
                if !files.iter().all(|(_, at)| named(at)) || !self.under(&place)? {
                    continue;
                }
                self.changes(id)?;
                for (file, at) in files {
                    self.db.run("update page set work = 0 where file = ?", [file])?;
                    self.db.run("update file set work = null where id = ?", [file])?;
                    self.is_jacket(file, &at, Some(&place))?;
                }
                self.db.run("delete from work where id = ?", [id])?;
                self.set("changed", "1")?;
                self.pass_on(part, same)?;
            }
        }
        Ok(())
    }
    /// What you chose for a whole series may have been written on its cover, while that was its first chapter.
    fn pass_on(&self, series: i64, from: Option<Vec<u8>>) -> R<()> {
        let sql = "select same from work where part = ? and same is not null order by spot limit 1";
        let (Some(from), Some(to)) = (from, self.db.one(sql, [series], |r| r.get::<_, Vec<u8>>(0))?) else {
            return Ok(());
        };
        let sql = "select what, spot, value, at from yours.fact where about = ?";
        let read = |r: &rusqlite::Row| {
            Ok(Fact { about: to.clone(), what: r.get(0)?, spot: r.get(1)?, value: r.get(2)?, at: r.get(3)? })
        };
        for fact in self.db.all(sql, [from], read)? {
            if liked::WHAT.contains(&fact.what.as_str()) && !["retitle", "renumber"].contains(&fact.what.as_str()) {
                self.keep(&fact)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
