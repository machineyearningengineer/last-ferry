//! What Ferry remembers about a folder. It can be thrown away and rebuilt, because the files are the truth.
use crate::{
    R,
    cbz::in_order,
    seal::{Page, Print, hex, sha},
};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    ffi::OsStr,
    fs::Metadata,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

/// If none of these moved, the file hasn't been touched, so there's no need to read it again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stamp {
    pub size: i64,
    pub changed: i64,
    pub touched: i64,
    pub inode: i64,
}
impl Stamp {
    pub fn of(m: &Metadata) -> Stamp {
        Stamp {
            size: m.size() as i64,
            changed: m.mtime() * 1_000_000_000 + m.mtime_nsec(),
            touched: m.ctime() * 1_000_000_000 + m.ctime_nsec(),
            inode: m.ino() as i64,
        }
    }
}

/// One picture, and where its bytes are on this disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub page: Page,
    pub start: u64,
    pub packed: u64,
    pub squeezed: bool,
}
#[derive(Default)]
pub struct Opened {
    pub pages: Vec<Found>,
    pub sealed: Option<Vec<u8>>,
    pub trouble: Vec<String>,
}
pub struct Work {
    pub title: String,
    pub series: Option<String>,
    pub pages: Vec<Page>,
    pub sealed: Option<Vec<u8>>,
}
pub struct Place {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub found: Found,
}

pub struct Shelf {
    db: Connection,
    pub root: PathBuf,
}
fn stamp(r: &rusqlite::Row, at: usize) -> rusqlite::Result<Stamp> {
    Ok(Stamp { size: r.get(at)?, changed: r.get(at + 1)?, touched: r.get(at + 2)?, inode: r.get(at + 3)? })
}
fn found(r: &rusqlite::Row, at: usize) -> rusqlite::Result<Found> {
    Ok(Found {
        name: r.get(at)?,
        page: Page { print: r.get(at + 1)?, kind: r.get(at + 2)?, bytes: r.get::<_, i64>(at + 3)? as u64 },
        start: r.get::<_, i64>(at + 4)? as u64,
        packed: r.get::<_, i64>(at + 5)? as u64,
        squeezed: r.get(at + 6)?,
    })
}
const FOUND: &str = "name, print, kind, bytes, start, packed, squeezed";

impl Shelf {
    pub fn open(home: &Path, root: &Path) -> R<Shelf> {
        std::fs::create_dir_all(home)?;
        let db = Connection::open(home.join(format!("{}.db", &hex(&sha(root.as_os_str().as_bytes()))[..16])))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "wal")?;
        db.pragma_update(None, "synchronous", "normal")?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.execute_batch("create table if not exists file(id integer primary key, path blob unique, size, changed, touched, inode, sealed blob, trouble text not null default '');
            create table if not exists page(file integer references file on delete cascade, spot integer, name text, print blob, kind text, bytes, start, packed, squeezed, primary key(file, spot)) without rowid;
            create index if not exists by_print on page(print);
            create table if not exists release(print blob primary key, raw blob, item text, spot integer);
            create table if not exists own(name text primary key, value);")?;
        Ok(Shelf { db, root: root.to_path_buf() })
    }
    pub fn again(&self, home: &Path) -> R<Shelf> {
        Shelf::open(home, &self.root)
    }
    fn key<'a>(&self, path: &'a Path) -> &'a [u8] {
        path.strip_prefix(&self.root).unwrap_or(path).as_os_str().as_bytes()
    }
    pub fn begin(&self) -> R<()> {
        Ok(self.db.execute_batch("begin")?)
    }
    pub fn commit(&self) -> R<()> {
        Ok(self.db.execute_batch("commit")?)
    }
    pub fn stamps(&self) -> R<std::collections::HashMap<PathBuf, Stamp>> {
        self.db
            .prepare("select path, size, changed, touched, inode from file")?
            .query_map([], |r| Ok((self.root.join(OsStr::from_bytes(r.get_ref(0)?.as_blob()?)), stamp(r, 1)?)))?
            .map(|x| Ok(x?))
            .collect()
    }
    pub fn save(&self, path: &Path, s: Stamp, o: &Opened) -> R<()> {
        let key = self.key(path);
        self.db.prepare_cached("delete from file where path = ?")?.execute([key])?;
        let id = self
            .db
            .prepare_cached(
                "insert into file(path, size, changed, touched, inode, sealed, trouble) values(?, ?, ?, ?, ?, ?, ?)",
            )?
            .insert(params![key, s.size, s.changed, s.touched, s.inode, o.sealed, o.trouble.join("\n")])?;
        let mut add = self.db.prepare_cached("insert into page values(?, ?, ?, ?, ?, ?, ?, ?, ?)")?;
        for (i, f) in o.pages.iter().enumerate() {
            add.execute(params![
                id,
                i as i64,
                f.name,
                f.page.print,
                f.page.kind,
                f.page.bytes as i64,
                f.start as i64,
                f.packed as i64,
                f.squeezed
            ])?;
        }
        Ok(())
    }
    pub fn forget(&self, path: &Path) -> R<()> {
        self.db.prepare_cached("delete from file where path = ?")?.execute([self.key(path)])?;
        Ok(())
    }
    pub fn pages(&self, path: &Path) -> R<Vec<Found>> {
        self.db
            .prepare_cached(&format!(
                "select {FOUND} from page where file = (select id from file where path = ?) order by spot"
            ))?
            .query_map([self.key(path)], |r| found(r, 0))?
            .map(|x| Ok(x?))
            .collect()
    }
    pub fn troubles(&self) -> R<Vec<(PathBuf, String)>> {
        self.db
            .prepare("select path, trouble from file where trouble <> '' order by path")?
            .query_map([], |r| Ok((OsStr::from_bytes(r.get_ref(0)?.as_blob()?).into(), r.get(1)?)))?
            .map(|x| Ok(x?))
            .collect()
    }
    /// Pages, bytes, and how many bytes are repeats of a page that's already here.
    pub fn totals(&self) -> R<(u64, u64, u64)> {
        Ok(self.db.query_row("select count(*), coalesce(sum(bytes), 0), coalesce(sum(bytes), 0) - (select coalesce(sum(b), 0) from (select max(bytes) b from page group by print)) from page", [], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64, r.get::<_, i64>(2)? as u64)))?)
    }
    /// Every place on this disk that holds a page.
    pub fn places(&self, print: &Print) -> R<Vec<Place>> {
        self.db.prepare_cached(&format!("select path, size, changed, touched, inode, {FOUND} from page join file on file.id = page.file where print = ?"))?
            .query_map([print], |r| Ok(Place { path: self.root.join(OsStr::from_bytes(r.get_ref(0)?.as_blob()?)), stamp: stamp(r, 1)?, found: found(r, 5)? }))?.map(|x| Ok(x?)).collect()
    }
    /// A CBZ is one work. So is a folder of loose pictures.
    pub fn works(&self) -> R<Vec<Work>> {
        let mut files: Vec<(PathBuf, i64, Option<Vec<u8>>)> = self
            .db
            .prepare("select path, id, sealed from file where id in (select file from page)")?
            .query_map([], |r| Ok((OsStr::from_bytes(r.get_ref(0)?.as_blob()?).into(), r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        files.sort_by_cached_key(|f| f.0.to_string_lossy().into_owned());
        files.sort_by(|a, b| in_order(&a.0.to_string_lossy(), &b.0.to_string_lossy()));
        let name = |p: Option<&Path>| p.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let mut get = self.db.prepare("select print, kind, bytes from page where file = ? order by spot")?;
        let (mut out, mut loose): (Vec<Work>, Option<PathBuf>) = (vec![], None);
        for (path, id, sealed) in files {
            let pages = get
                .query_map([id], |r| Ok(Page { print: r.get(0)?, kind: r.get(1)?, bytes: r.get::<_, i64>(2)? as u64 }))?
                .collect::<Result<Vec<_>, _>>()?;
            let up = path.parent();
            if crate::scan::archive(&path) {
                loose = None;
                out.push(Work {
                    title: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                    series: name(up),
                    pages,
                    sealed,
                })
            } else if loose.as_deref() == up {
                if let Some(w) = out.last_mut() {
                    w.pages.extend(pages)
                }
            } else {
                loose = up.map(Path::to_path_buf);
                out.push(Work {
                    title: name(up).or_else(|| name(Some(&self.root))).unwrap_or_default(),
                    series: name(up.and_then(Path::parent)),
                    pages,
                    sealed: None,
                })
            }
        }
        Ok(out)
    }
    /// The signed lists this folder is sharing.
    pub fn publish(&self, items: &[(Print, Vec<u8>, String)]) -> R<()> {
        self.begin()?;
        self.db.execute("delete from release", [])?;
        for (i, (print, raw, item)) in items.iter().enumerate() {
            self.db
                .prepare_cached("insert or ignore into release values(?, ?, ?, ?)")?
                .execute(params![print, raw, item, i as i64])?;
        }
        self.commit()
    }
    pub fn release(&self, print: &Print) -> R<Option<Vec<u8>>> {
        Ok(self
            .db
            .prepare_cached("select raw from release where print = ?")?
            .query_row([print], |r| r.get(0))
            .optional()?)
    }
    pub fn own(&self, name: &str) -> R<Option<String>> {
        Ok(self.db.query_row("select value from own where name = ?", [name], |r| r.get(0)).optional()?)
    }
    pub fn set(&self, name: &str, value: &str) -> R<()> {
        self.db.execute("insert or replace into own values(?, ?)", [name, value])?;
        Ok(())
    }
}
