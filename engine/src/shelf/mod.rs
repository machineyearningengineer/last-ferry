//! What Ferry remembers about a folder. It can be thrown away and rebuilt, because the files are the truth.
mod chapters;
mod db;
mod names;
mod rows;
mod yours;

use crate::{R, chapter, order, scan};
pub(crate) use chapters::Chapter;
use db::Db;
use ferry_core::{Print, PublicKey, format};
pub use rows::News;
use rows::{FOUND, SERIES, WORK, bytes, path};
pub(crate) use rows::{Found, Opened, Place, Sealed, Series, Stamp, Total, Work};
use rusqlite::{Row, params};
use serde_json::Value;
use std::{
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};
pub(crate) use yours::{Fact, Mark, Way};

/// The way from one folder to another, like `../Comics`. A phone moves an app's folders each time it's updated, but they
/// move together, so this stays the same and nothing has to be read again.
fn way(from: &Path, to: &Path) -> PathBuf {
    let shared = from.components().zip(to.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().skip(shared).map(|_| "..");
    up.map(PathBuf::from).chain(to.components().skip(shared).map(|c| PathBuf::from(c.as_os_str()))).collect()
}

/// How much news is kept.
const NEWS: i64 = 10_000;

/// One folder of comics, and what we know about it.
pub struct Shelf {
    db: Db,
    pub(crate) root: PathBuf,
}
impl Shelf {
    /// Opens what we know about the folder at `root`. `home` is where Ferry keeps its index.
    pub fn open(home: &Path, root: &Path) -> R<Shelf> {
        std::fs::create_dir_all(home)?;
        let home = &home.canonicalize()?;
        let name = Print::of(way(home, root).as_os_str().as_bytes()).to_string();
        let db = Db::open(&home.join(format!("{}-{}.db", name.get(..16).unwrap_or("shelf"), db::shape())))?;
        Ok(Shelf { db, root: root.to_path_buf() })
    }
    /// Another way into the same shelf, for another thread.
    pub(crate) fn again(&self, home: &Path) -> R<Shelf> {
        Shelf::open(home, &self.root)
    }
    fn short<'a>(&self, path: &'a Path) -> &'a Path {
        path.strip_prefix(&self.root).unwrap_or(path)
    }
    pub(crate) fn begin(&self) -> R<()> {
        self.db.run("begin immediate", []).map(drop)
    }
    pub(crate) fn commit(&self) -> R<()> {
        self.settle()?;
        self.db.run("commit", []).map(drop)
    }

    pub(crate) fn stamps(&self) -> R<std::collections::HashMap<PathBuf, Stamp>> {
        let sql = "select path, size, changed, touched, inode from file";
        Ok(self.db.all(sql, [], |r| Ok((self.root.join(path(r, 0)?), Stamp::read(r, 1)?)))?.into_iter().collect())
    }
    /// Writes down what a file holds, in place of whatever was known about it.
    pub(crate) fn save(&self, at: &Path, s: Stamp, o: &Opened) -> R<()> {
        let short = self.short(at);
        let was =
            self.db.one("select id, work from file where path = ?", [bytes(short)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (id, old): (Option<i64>, Option<i64>) = was.map_or((None, None), |(id, work)| (Some(id), work));
        // Looking again at a file that's still the same mustn't take back a list that people are using.
        let same = self.pages(at)?.iter().map(|f| f.print).eq(o.pages.iter().map(|f| f.print))
            && o.sealed.as_ref().is_none_or(|s| matches!(self.release(&Print::of(&s.raw)), Ok(Some(_))));
        if let Some(id) = id {
            self.db.run("delete from page where file = ?", [id])?;
        }
        let work = match old {
            _ if o.pages.is_empty() => None,
            Some(work) if same => Some(work),
            _ => Some(self.work(short, o.sealed.as_ref())?),
        };
        self.db.run(
            "insert into file(path, spot, work, size, changed, touched, inode, trouble) values(?, ?, ?, ?, ?, ?, ?, ?)
             on conflict(path) do update set work = excluded.work, size = excluded.size, changed = excluded.changed,
             touched = excluded.touched, inode = excluded.inode, trouble = excluded.trouble, hurt = 0",
            params![
                bytes(short),
                order::key(&short.to_string_lossy()),
                work,
                s.size,
                s.changed,
                s.touched,
                s.inode,
                o.trouble.join("\n")
            ],
        )?;
        let file = id.unwrap_or_else(|| self.db.last_id());
        if let Some(work) = work {
            if let Some(s) = &o.sealed {
                self.recall(work, &yours::same(s.list.pages.iter().map(|p| p.print)))?;
            }
            // A folder of loose pictures is called the same however many it holds, so it's only named once.
            if o.about.is_some() {
                self.describe(work, o.about.as_ref())?;
            } else if old != Some(work) {
                self.describe(work, self.said_beside(at).as_ref())?;
            }
            for (i, f) in o.pages.iter().enumerate() {
                self.db.run(
                    "insert into page values(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![
                        file,
                        i as i64,
                        work,
                        f.name,
                        f.print.as_bytes(),
                        f.picture.mime(),
                        f.bytes as i64,
                        f.size.wide,
                        f.size.tall,
                        f.start as i64,
                        f.packed as i64,
                        f.squeezed
                    ],
                )?;
            }
        }
        if let Some(beside) = self.described_by(short)? {
            self.describe(beside, o.about.as_ref())?;
        }
        self.tidy(old.filter(|old| Some(*old) != work))
    }
    /// The work this file belongs to, ready to be signed again unless the publisher already did.
    fn work(&self, file: &Path, sealed: Option<&Sealed>) -> R<i64> {
        let name = |p: Option<&Path>| p.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let mut up = file.parent();
        let (place, title, series) = if scan::archive(file) {
            let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            // A folder for each volume is only a shelf inside the series.
            match (name(up), up.and_then(Path::parent).filter(|p| !p.as_os_str().is_empty())) {
                (Some(volume), Some(above)) if chapter::volume(&volume) => {
                    up = Some(above);
                    let told = chapter::read(&stem, Some(""), None);
                    let title = if told.volume.is_some() { stem } else { format!("{volume} {stem}") };
                    (bytes(file).to_vec(), title, name(up))
                }
                (series, _) => (bytes(file).to_vec(), stem, series),
            }
        } else {
            let root = || name(Some(&self.root)).unwrap_or_default();
            ([up.map_or(&[][..], bytes), b"/"].concat(), name(up).unwrap_or_else(root), name(up.and_then(Path::parent)))
        };
        let title = sealed.map_or(title, |s| s.list.title.clone());
        let by = sealed.map(|s| s.list.by.to_string());
        let print = sealed.map(|s| *Print::of(&s.raw).as_bytes());
        let raw = sealed.map(|s| &s.raw);
        let folder = if scan::archive(file) { up } else { up.and_then(Path::parent) };
        let folder = folder.map(bytes).filter(|f| !f.is_empty()).map(|f| [f, b"/"].concat());
        let (whole, called) = (folder.as_ref().unwrap_or(&place), series.as_ref().unwrap_or(&title));
        self.set("changed", "1")?;
        if let Some(id) = self.db.one("select id from work where place = ?", [&place], |r| r.get(0))? {
            let sql = "update work set title = ?, sealed = ?, \"by\" = ?, release = ?, raw = ? where id = ?";
            self.db.run(sql, params![title, raw.is_some(), by, print, raw, id])?;
            self.db.run("update series set title = ? where place = ?", params![called, whole])?;
            return Ok(id);
        }
        let spot = |place: &[u8]| order::key(&String::from_utf8_lossy(place));
        let sql = "insert into series(place, spot, title) values(?, ?, ?) on conflict do nothing";
        self.db.run(sql, params![whole, spot(whole), called])?;
        let part: Option<i64> = self.db.one("select id from series where place = ?", [whole], |r| r.get(0))?;
        let sql = "insert into work(place, spot, part, title, series, sealed, \"by\", release, raw) values(?, ?, ?, ?, ?, ?, ?, ?, ?)";
        self.db.run(sql, params![place, spot(&place), part, title, series, raw.is_some(), by, print, raw])?;
        let id = self.db.last_id();
        self.tell("work.added", &serde_json::json!({ "title": title, "series": series }))?;
        Ok(id)
    }
    /// A work with no files left isn't a work.
    fn tidy(&self, work: Option<i64>) -> R<()> {
        let Some(id) = work else { return Ok(()) };
        self.set("changed", "1")?;
        self.db.run("update work set sealed = 0, \"by\" = null, release = null, raw = null where id = ?", [id])?;
        let sql =
            "delete from work where id = ?1 and not exists(select 1 from file where work = ?1) returning title, series";
        let gone = self.db.one(sql, [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
        match gone {
            Some((title, series)) => {
                self.tell("work.removed", &serde_json::json!({ "title": title, "series": series }))
            }
            None => Ok(()),
        }
    }
    pub(crate) fn forget(&self, at: &Path) -> R<()> {
        let key = bytes(self.short(at));
        let Some(work) = self.db.one("select work from file where path = ?", [key], |r| r.get(0))? else {
            return Ok(());
        };
        self.db.run("delete from file where path = ?", [key])?;
        if let Some(beside) = self.described_by(self.short(at))? {
            self.describe(beside, None)?;
        }
        self.tidy(work)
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
    /// Every place on this disk that holds a page.
    pub(crate) fn places(&self, print: &Print) -> R<Vec<Place>> {
        let sql = format!(
            "select path, size, changed, touched, inode, {FOUND} from page join file on file.id = page.file where print = ?"
        );
        let place = |r: &Row| {
            Ok(Place { path: self.root.join(path(r, 0)?), stamp: Stamp::read(r, 1)?, found: Found::read(r, 5)? })
        };
        self.db.all(&sql, [print.as_bytes()], place)
    }
    /// Whether a page is in a file that isn't known to be damaged.
    pub(crate) fn holds(&self, print: &Print) -> R<bool> {
        let sql = "select 1 from page join file on file.id = page.file where print = ? and hurt = 0 limit 1";
        Ok(self.db.one(sql, [print.as_bytes()], |_| Ok(()))?.is_some())
    }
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
    /// The publisher's own seal, if this file came with one.
    pub(crate) fn seal_in(&self, at: &Path) -> R<Option<Vec<u8>>> {
        let sql = "select raw from work join file on file.work = work.id where path = ? and sealed = 1";
        self.db.one(sql, [bytes(self.short(at))], |r| r.get(0))
    }
    pub(crate) fn troubles(&self) -> R<Vec<(PathBuf, String)>> {
        let sql = "select path, trouble from file where trouble <> '' order by path";
        self.db.all(sql, [], |r| Ok((path(r, 0)?.to_path_buf(), r.get(1)?)))
    }
    pub(crate) fn total(&self) -> R<Total> {
        let n = |r: &Row, at| r.get::<_, i64>(at).map(|n| n as u64);
        let read = |r: &Row| Ok(Total { works: n(r, 0)?, pages: n(r, 1)?, bytes: n(r, 2)?, twice: n(r, 3)? });
        self.db
            .one("select works, pages, bytes, twice from total", [], read)?
            .ok_or_else(|| "the index is damaged".into())
    }
    /// One screen of series, in reading order, after the one at `spot`.
    pub(crate) fn series(&self, spot: &[u8], most: usize) -> R<Vec<Series>> {
        let sql = format!("{SERIES} where spot > ? order by spot limit ?");
        self.db.all(&sql, params![spot, most as i64], Series::read)
    }
    /// The series these works are in.
    pub(crate) fn series_with(&self, works: &[i64]) -> R<Vec<i64>> {
        let one = |id| self.db.one("select part from work where id = ?", [id], |r| r.get(0));
        Ok(works.iter().map(one).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
    }
    /// One screen of the shelf, in reading order, after the one at `spot`.
    pub(crate) fn works(&self, spot: &[u8], most: usize) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where spot > ? order by spot limit ?"), params![spot, most as i64], Work::read)
    }
    /// The work this page is in. If it's in several, any of them.
    pub(crate) fn work_with(&self, page: &Print) -> R<Option<i64>> {
        self.db.one("select work from page where print = ? limit 1", [page.as_bytes()], |r| r.get(0))
    }
    /// The work with this signed list.
    pub(crate) fn work_of(&self, release: &Print) -> R<Option<Work>> {
        self.db.one(&format!("{WORK} where release = ? limit 1"), [release.as_bytes()], Work::read)
    }
    /// A few works that nobody has signed yet.
    pub(crate) fn unsigned(&self, most: usize) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where \"by\" is null order by id limit ?"), [most as i64], Work::read)
    }
    /// The signed list for a work. With nothing in it, the work isn't shared.
    pub(crate) fn sign(&self, work: i64, pages: &[Found], by: PublicKey, raw: Option<&[u8]>) -> R<()> {
        self.recall(work, &yours::same(pages.iter().map(|f| f.print)))?;
        let print = raw.map(|raw| *Print::of(raw).as_bytes());
        let sql = "update work set \"by\" = ?, release = ?, raw = ? where id = ?";
        self.db.run(sql, params![by.to_string(), print, raw, work]).map(drop)
    }
    /// Everything that's shared, for the signed shelf.
    pub(crate) fn items(&self) -> R<Vec<format::Item>> {
        let sql = "select \"by\", release, title, series from work where release is not null order by spot";
        let rows = self.db.all(sql, [], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let item = |(by, print, title, series): (String, _, _, _)| {
            let from = PublicKey::read(&by)?;
            Some(format::Item {
                from,
                release: Print::from_bytes(print),
                title,
                series,
                label: None,
                date: None,
                docks: None,
            })
        };
        Ok(rows.into_iter().filter_map(item).collect())
    }
    pub(crate) fn release(&self, print: &Print) -> R<Option<Vec<u8>>> {
        self.db.one("select raw from work where release = ? limit 1", [print.as_bytes()], |r| r.get(0))
    }

    /// Writes something down for people and agents who follow along. The first look at a folder isn't news.
    pub(crate) fn tell(&self, kind: &str, about: &Value) -> R<()> {
        if self.own("known")?.is_none() {
            return Ok(());
        }
        self.db.run("insert into news(at, kind, about) values(unixepoch(), ?, ?)", params![kind, about.to_string()])?;
        self.db.run("delete from news where id <= ?", [self.db.last_id() - NEWS]).map(drop)
    }
    /// What happened after `after`, oldest first.
    pub fn news(&self, after: i64, most: usize) -> R<Vec<News>> {
        let sql = "select id, strftime('%Y-%m-%dT%H:%M:%SZ', at, 'unixepoch'), kind, about from news where id > ? order by id limit ?";
        let rows = self
            .db
            .all(sql, params![after, most as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?;
        rows.into_iter()
            .map(|(id, at, kind, about)| Ok(News { id, at, kind, about: serde_json::from_str(&about)? }))
            .collect()
    }
    /// The first and last news we still have.
    pub fn news_ends(&self) -> R<(i64, i64)> {
        let end = |way| self.db.one(&format!("select id from news order by id {way} limit 1"), [], |r| r.get(0));
        Ok((end("asc")?.unwrap_or(0), end("desc")?.unwrap_or(0)))
    }

    pub(crate) fn own(&self, name: &str) -> R<Option<String>> {
        self.db.one("select value from own where name = ?", [name], |r| r.get(0))
    }
    pub(crate) fn set(&self, name: &str, value: &str) -> R<()> {
        self.db.run("insert or replace into own values(?, ?)", [name, value]).map(drop)
    }
}
#[cfg(test)]
mod tests;
