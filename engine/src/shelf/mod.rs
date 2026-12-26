//! What Ferry remembers about a folder. It can be thrown away and rebuilt, because the files are the truth.
mod again;
mod away;
mod change;
mod chapters;
mod db;
mod entries;
pub(crate) mod filter;
mod fixes;
mod gone;
mod health;
mod hidden;
pub(crate) mod liked;
mod names;
mod origin;
pub(crate) mod own;
mod people;
pub(crate) mod piles;
mod places;
mod rows;
mod sift;
mod signed;
mod yours;

use crate::{R, chapter, order, scan};
pub(crate) use away::numbered;
pub(crate) use chapters::Chapter;
use db::Db;
pub(crate) use db::GAP;
pub(crate) use entries::{Entry, Id, LISTS, Says, by_link, entries_in, spot};
use ferry_core::Print;
use liked::Rating;
pub(crate) use places::Elsewhere;
pub use rows::News;
pub(crate) use rows::{Away, Found, Opened, Place, Sealed, Series, Stamp, Total, Work, told};
use rows::{FOUND, WORK, bytes, path};
use rusqlite::{Row, params};
use serde_json::Value;
pub(crate) use sift::{Sift, Sort, Stage};
pub(crate) use signed::{Listed, named};
use std::path::{Path, PathBuf};
pub(crate) use yours::{At, Fact, Mark, Reached, Way, same};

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
    called: String,
    pub(crate) root: PathBuf,
}
impl Shelf {
    /// Opens what we know about the folder at `root`. `home` is where Ferry keeps its index.
    pub fn open(home: &Path, root: &Path) -> R<Shelf> {
        crate::disk::make(home)?;
        let home = &home.canonicalize()?;
        let called = own::called(home, root);
        let (db, _) = Db::open(&home.join(format!("{called}-{}.db", db::shape())), &db::IDLE)?;
        Ok(Shelf { db, called, root: root.to_path_buf() })
    }
    /// For a program that answers many questions. Say no before it ends, so everything's tidied.
    pub fn keep_open(yes: bool) {
        db::IDLE.keep(yes);
    }
    /// Another way into the same shelf, for another thread.
    pub(crate) fn again(&self, home: &Path) -> R<Shelf> {
        Shelf::open(home, &self.root)
    }
    fn short<'a>(&self, path: &'a Path) -> &'a Path {
        path.strip_prefix(&self.root).unwrap_or(path)
    }

    pub(crate) fn stamps(&self) -> R<std::collections::HashMap<PathBuf, Stamp>> {
        let sql = "select path, size, changed, touched, inode from file";
        Ok(self.db.all(sql, [], |r| Ok((self.root.join(path(r, 0)?), Stamp::read(r, 1)?)))?.into_iter().collect())
    }
    /// Writes down what a file holds, in place of whatever was known about it.
    pub(crate) fn save(&self, at: &Path, s: Stamp, o: &Opened) -> R<()> {
        let short = self.short(at);
        self.doubt(at, false)?;
        let was =
            self.db.one("select id, work from file where path = ?", [bytes(short)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (id, mut old): (Option<i64>, Option<i64>) = was.map_or((None, None), |(id, work)| (Some(id), work));
        let back = self.unsealed(at, o, old)?;
        let (sealed, about) = (o.sealed.as_ref().or(back.as_ref()), origin::told(o, back.as_ref()));
        let lands = o.away.as_ref().map(|away| self.free(away, sealed)).transpose()?;
        if let Some(s) = sealed.filter(|_| id.is_none() && lands.is_none()) {
            old = self.came(&Print::of(&s.raw), short)?;
        }
        // Looking again at a file that's still the same mustn't take back a list that people are using.
        let same = self.pages(at)?.iter().map(|f| f.print).eq(o.pages.iter().map(|f| f.print))
            && sealed.is_none_or(|s| matches!(self.release(&Print::of(&s.raw)), Ok(Some(_))));
        if let Some(id) = id {
            self.db.run("delete from page where file = ?", [id])?;
        }
        let work = match old {
            _ if o.pages.is_empty() => None,
            Some(work) if same => Some(work),
            _ => Some(self.work(lands.as_deref().unwrap_or(short), sealed, o.away.as_ref())?),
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
            if let Some(s) = sealed {
                // Your own comic, back with your own seal in it. That's what you signed, so it isn't signed again.
                let print = Print::of(&s.raw);
                self.db
                    .run("update work set sealed = 1 where id = ? and release = ?", params![work, print.as_bytes()])?;
                self.recall(work, &yours::same(s.list.files.iter().map(|p| p.print)))?;
            }
            // A folder of loose pictures is called the same however many it holds, so it's only named once.
            if about.is_some() {
                self.describe(work, about.as_ref())?;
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
                        f.kind.name(),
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
    fn work(&self, file: &Path, sealed: Option<&Sealed>, away: Option<&Away>) -> R<i64> {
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
        let was_by = sealed.and_then(|s| s.list.was.as_ref()).map_or(String::new(), |was| was.from.to_string());
        let folder = if scan::archive(file) { up } else { up.and_then(Path::parent) };
        let folder = folder.map(bytes).filter(|f| !f.is_empty()).map(|f| [f, b"/"].concat());
        let (whole, called) = (folder.as_ref().unwrap_or(&place), series.as_ref().unwrap_or(&title));
        let source = away.map_or("", |a| &a.source);
        let away = away.map_or(0, |a| if a.asleep { 2 } else { 1 });
        // People are only told about what's here.
        let tell = || {
            self.set("changed", "1")?;
            self.tell("work.added", &serde_json::json!({ "title": title, "series": series }))
        };
        let lone = sealed.filter(|_| folder.is_none()).map(|s| self.lone(s, &place)).transpose()?;
        let whole = lone.as_ref().unwrap_or(whole);
        let was: Option<(i64, i64)> =
            self.db.one("select id, away from work where place = ?", [&place], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if let Some((id, was)) = was {
            self.changes(id)?;
            let sql = "update work set title = ?, sealed = ?, \"by\" = ?, release = ?, raw = ?, away = ?, source = ?, was = ? where id = ?";
            self.db.run(sql, params![title, raw.is_some(), by, print, raw, away, source, was_by, id])?;
            if away == 0 {
                if was == 0 { self.set("changed", "1")? } else { tell()? }
            }
            self.db.run("update series set title = ? where place = ?", params![called, whole])?;
            return Ok(id);
        }
        let spot = |place: &[u8]| order::key(&String::from_utf8_lossy(place));
        let sql = "insert into series(place, spot, title) values(?, ?, ?) on conflict do nothing";
        self.db.run(sql, params![whole, spot(whole), called])?;
        let part: Option<i64> = self.db.one("select id from series where place = ?", [whole], |r| r.get(0))?;
        let sql = "insert into work(place, spot, part, title, series, sealed, \"by\", release, raw, away, source, was) values(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        self.db.run(
            sql,
            params![place, spot(&place), part, title, series, raw.is_some(), by, print, raw, away, source, was_by],
        )?;
        let id = self.db.last_id();
        if away == 0 {
            tell()?;
        }
        Ok(id)
    }
    /// A work with no files left isn't a work.
    fn tidy(&self, work: Option<i64>) -> R<()> {
        let Some(id) = work else { return Ok(()) };
        self.changes(id)?;
        self.db.run("update work set sealed = 0, \"by\" = null, release = null, raw = null where id = ?", [id])?;
        let sql = "delete from work where id = ?1 and not exists(select 1 from file where work = ?1) returning title, series, away";
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)? > 0));
        match self.db.one(sql, [id], read)? {
            Some((.., true)) => Ok(()),
            Some((title, series, _)) => {
                self.set("changed", "1")?;
                self.tell("work.removed", &serde_json::json!({ "title": title, "series": series }))
            }
            None => self.set("changed", "1"),
        }
    }
    pub(crate) fn forget(&self, at: &Path) -> R<()> {
        let key = bytes(self.short(at));
        let Some(work) = self.db.one("select work from file where path = ?", [key], |r| r.get(0))? else {
            return Ok(());
        };
        self.doubt(at, false)?;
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
            "select path, size, changed, touched, inode, {FOUND} from page join file on file.id = page.file where print = ? and packed > 0"
        );
        let place = |r: &Row| {
            Ok(Place { path: self.root.join(path(r, 0)?), stamp: Stamp::read(r, 1)?, found: Found::read(r, 5)? })
        };
        self.db.all(&sql, [print.as_bytes()], place)
    }
    /// Whether a page is in a file that isn't known to be damaged.
    pub(crate) fn holds(&self, print: &Print) -> R<bool> {
        let sql =
            "select 1 from page join file on file.id = page.file where print = ? and packed > 0 and hurt = 0 limit 1";
        Ok(self.db.one(sql, [print.as_bytes()], |_| Ok(()))?.is_some())
    }
    /// The files a page is in, without any that are known to be damaged or couldn't be read last time.
    pub(crate) fn holding(&self, print: &Print) -> R<Vec<PathBuf>> {
        let sql = "select path from page join file on file.id = page.file where print = ? and packed > 0 and hurt = 0
            and not exists(select 1 from own where name = 'doubt ' || file.id)";
        self.db.all(sql, [print.as_bytes()], |r| Ok(self.root.join(path(r, 0)?)))
    }
    /// The publisher's own seal, if this file came with one.
    pub(crate) fn seal_in(&self, at: &Path) -> R<Option<Vec<u8>>> {
        let sql = "select raw from work join file on file.work = work.id where path = ? and sealed = 1";
        self.db.one(sql, [bytes(self.short(at))], |r| r.get(0))
    }
    pub(crate) fn total(&self) -> R<Total> {
        let n = |r: &Row, at| r.get::<_, i64>(at).map(|n| n as u64);
        let read = |r: &Row| Ok(Total { works: n(r, 0)?, pages: n(r, 1)?, bytes: n(r, 2)?, twice: n(r, 3)? });
        self.db
            .one("select works, pages, bytes, twice from total", [], read)?
            .ok_or_else(|| "the index is damaged".into())
    }
    /// One screen of series, in reading order, after the one at `spot`.
    #[cfg(test)]
    pub(crate) fn series(&self, spot: &[u8], most: usize) -> R<Vec<Series>> {
        Ok(self.sifted(&Sift::default(), spot, most)?.0)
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
}
#[cfg(test)]
mod tests;
