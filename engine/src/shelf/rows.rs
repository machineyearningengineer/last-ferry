//! One row of each kind, and how it's read.
use super::{fixes::Fix, liked::Rating, yours::At};
use crate::about::About;
use ferry_core::{Kind, Print, format, picture::Size};
use rusqlite::{Row, types::Type};
use serde_json::Value;
use std::{
    ffi::OsStr,
    fs::Metadata,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

/// If none of these moved, the file hasn't been touched, so there's no need to read it again.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Stamp {
    pub(crate) size: i64,
    pub(crate) changed: i64,
    pub(crate) touched: i64,
    pub(crate) inode: i64,
}
impl Stamp {
    pub(crate) fn of(m: &Metadata) -> Stamp {
        let nanos = |s: i64, n: i64| s.saturating_mul(1_000_000_000).saturating_add(n);
        Stamp {
            size: m.size() as i64,
            changed: nanos(m.mtime(), m.mtime_nsec()),
            touched: nanos(m.ctime(), m.ctime_nsec()),
            inode: m.ino() as i64,
        }
    }
    pub(super) fn read(r: &Row, at: usize) -> rusqlite::Result<Stamp> {
        Ok(Stamp { size: r.get(at)?, changed: r.get(at + 1)?, touched: r.get(at + 2)?, inode: r.get(at + 3)? })
    }
}

/// One page, and where its bytes are in its file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) name: String,
    pub(crate) print: Print,
    pub(crate) kind: Kind,
    pub(crate) size: Size,
    pub(crate) bytes: u64,
    pub(crate) start: u64,
    pub(crate) packed: u64,
    pub(crate) squeezed: bool,
}
pub(super) const FOUND: &str =
    "page.name, page.print, page.kind, page.bytes, page.wide, page.tall, page.start, page.packed, page.squeezed";
impl Found {
    pub(super) fn read(r: &Row, at: usize) -> rusqlite::Result<Found> {
        let kind: String = r.get(at + 2)?;
        let odd = || rusqlite::Error::InvalidColumnType(at + 2, "kind".into(), Type::Text);
        Ok(Found {
            name: r.get(at)?,
            print: Print::from_bytes(r.get(at + 1)?),
            kind: Kind::read(&kind).ok_or_else(odd)?,
            bytes: r.get::<_, i64>(at + 3)? as u64,
            size: Size { wide: r.get(at + 4)?, tall: r.get(at + 5)? },
            start: r.get::<_, i64>(at + 6)? as u64,
            packed: r.get::<_, i64>(at + 7)? as u64,
            squeezed: r.get(at + 8)?,
        })
    }
    pub(crate) fn page(&self) -> format::File {
        format::File {
            print: self.print,
            kind: self.kind.clone(),
            bytes: self.bytes,
            wide: Some(self.size.wide.into()),
            tall: Some(self.size.tall.into()),
            alt: None,
            whole: None,
        }
    }
    /// Whether this version can show it.
    pub(crate) fn opens(&self) -> bool {
        self.kind.picture().is_some()
    }
}
/// How big a page will be, going by its list. One that doesn't say gets the shape of an ordinary page.
pub(crate) fn told(page: &format::File) -> Size {
    let side = |n: Option<u64>, or| n.and_then(|n| u32::try_from(n).ok()).unwrap_or(or);
    Size { wide: side(page.wide, 1000), tall: side(page.tall, 1467) }
}

/// A publisher's own signed list, found inside a CBZ and already checked.
pub(crate) struct Sealed {
    pub(crate) raw: Vec<u8>,
    pub(crate) list: format::Release,
}
/// Everything one file turned out to hold.
#[derive(Default)]
pub(crate) struct Opened {
    pub(crate) pages: Vec<Found>,
    pub(crate) sealed: Option<Sealed>,
    /// A publisher's seal that doesn't fit these pages any more.
    pub(crate) broken: Option<Vec<u8>>,
    /// What it says about itself, which nobody checked. Loose pictures say nothing.
    pub(crate) about: Option<About>,
    pub(crate) trouble: Vec<String>,
    /// The disk couldn't give all of it, so there may be more in there.
    pub(crate) unread: bool,
    /// It's only a list, for a chapter that isn't here yet.
    pub(crate) away: Option<Away>,
}
/// A chapter that isn't here yet.
pub(crate) struct Away {
    /// Where its file will go, if nothing has that name by then.
    pub(crate) lands: PathBuf,
    /// Nobody asked for it. It comes when you open it.
    pub(crate) asleep: bool,
    /// The key of whoever has its pages.
    pub(crate) source: String,
}

/// One work on the shelf. `spot` is where to carry on from.
#[derive(Clone)]
pub(crate) struct Work {
    pub(crate) id: i64,
    pub(crate) title: String,
    pub(crate) series: Option<String>,
    pub(crate) pages: u64,
    pub(crate) bytes: u64,
    pub(crate) spot: Vec<u8>,
    pub(crate) release: Option<Print>,
    /// The first page that can be shown. Without one there's nothing here to read, only to keep.
    pub(crate) cover: Option<Print>,
    /// Read from right to left.
    pub(crate) leftward: bool,
    /// Where you are in it.
    pub(crate) at: At,
    /// Its own name, if it has one besides its number.
    pub(crate) name: String,
    pub(crate) date: String,
    /// What to show, such as "Chapter 10.5".
    pub(crate) label: String,
    pub(crate) front: String,
    pub(crate) volume: Option<u32>,
    pub(crate) number: Option<u32>,
    pub(crate) revision: u32,
    /// Who translated it.
    pub(crate) maker: String,
    pub(crate) lang: String,
    pub(super) chapter: Option<i64>,
    /// What its pages are, together.
    pub(super) same: Option<Vec<u8>>,
    /// When you last opened it.
    pub(super) seen: Option<i64>,
    /// 0 is here, 1 is on its way, 2 comes when you open it.
    away: i64,
    /// Who signed it.
    pub(super) by: Option<String>,
    /// The key of whoever published it, before the one who signed this changed it.
    pub(super) was: String,
    /// How it stands beside the other versions its publisher signed. Only a chapter's editions know.
    pub(crate) fix: Fix,
}
/// Somewhere on this disk that holds a page.
pub(crate) struct Place {
    pub(crate) path: PathBuf,
    pub(crate) stamp: Stamp,
    pub(crate) found: Found,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Total {
    pub(crate) works: u64,
    pub(crate) pages: u64,
    pub(crate) bytes: u64,
    /// Bytes that are repeats of a page that's already here.
    pub(crate) twice: u64,
}
/// Something that happened to the shelf.
pub struct News {
    /// They only go up.
    pub id: i64,
    /// When, in UTC.
    pub at: String,
    /// What kind of thing, such as `work.added`.
    pub kind: String,
    /// What it happened to.
    pub about: Value,
}
/// Works that belong together, and what to show for them.
pub(crate) struct Series {
    pub(crate) id: i64,
    pub(crate) place: Vec<u8>,
    pub(crate) title: String,
    pub(crate) works: u64,
    pub(crate) chapters: u64,
    /// Whole chapters skipped between known numbers. An unsaved chapter still has a number.
    pub(crate) missing: u64,
    /// How many of its chapters are really here.
    pub(crate) saved: u64,
    pub(crate) cover: Option<Print>,
    /// The first work, which is the only one if there's just one.
    pub(crate) first: Option<Print>,
    /// How many chapters you've finished.
    pub(crate) done: u64,
    /// What it's about, from the first work that says.
    pub(crate) blurb: String,
    pub(crate) rating: Option<Rating>,
    pub(crate) nickname: Option<String>,
    pub(super) picked: bool,
}
pub(super) const SERIES: &str = "select id, place, title, works,
    coalesce((select page.print from jacket join file on file.id = jacket.file join page on page.file = file.id
     where jacket.place = series.place and file.hurt = 0 order by jacket.spot, jacket.file, page.spot limit 1),
    (select page.print from work join file on file.work = work.id join page on page.file = file.id where work.part = series.id
     and page.kind in ('image/avif', 'image/webp', 'image/png', 'image/jpeg') order by work.spot, work.id, file.spot, file.id, page.spot limit 1)),
    (select release from work where part = series.id order by spot limit 1), done,
    coalesce(nullif(synopsis, ''), (select blurb from work where part = series.id and blurb <> '' order by spot limit 1), ''), chapters, saved, rating, nullif(nickname, ''),
    case when jacket <> '' then (select page.print from page join file on file.id = page.file join work on work.id = page.work
        where page.print = unhex(series.jacket) and work.part = series.id and work.away = 0 and file.hurt = 0 and page.packed > 0
        and page.kind in ('image/avif','image/webp','image/png','image/jpeg') limit 1) end, missing from series";
impl Series {
    pub(crate) fn display(&self) -> &str {
        self.nickname.as_deref().unwrap_or(&self.title)
    }
    pub(super) fn read(r: &Row) -> rusqlite::Result<Series> {
        let picked = r.get::<_, Option<_>>(12)?.map(Print::from_bytes);
        Ok(Series {
            id: r.get(0)?,
            place: r.get(1)?,
            title: r.get(2)?,
            works: r.get::<_, i64>(3)? as u64,
            picked: picked.is_some(),
            cover: picked.or(r.get::<_, Option<_>>(4)?.map(Print::from_bytes)),
            first: r.get::<_, Option<_>>(5)?.map(Print::from_bytes),
            done: r.get::<_, i64>(6)? as u64,
            blurb: r.get(7)?,
            chapters: r.get::<_, i64>(8)? as u64,
            missing: r.get::<_, i64>(13)? as u64,
            saved: r.get::<_, i64>(9)? as u64,
            nickname: r.get(11)?,
            rating: Rating::read(&r.get::<_, String>(10)?),
        })
    }
}
pub(super) const WORK: &str = "select id, title, series, pages, bytes, spot, release, (select page.print from file join page on page.file = file.id where file.work = work.id and page.kind in ('image/avif', 'image/webp', 'image/png', 'image/jpeg') order by file.spot, file.id, page.spot limit 1), leftward, page, done, coalesce(retitle,name), date, label, front, volume, number, revision, maker, lang, chapter, same, seen, away, \"by\", was, renumber from work";
impl Work {
    /// How far you've read, so what people say about later pages stays covered.
    pub(crate) fn through(&self) -> u64 {
        if self.at.done { self.pages } else { u64::from(self.at.page.unwrap_or(0)) }
    }
    pub(crate) fn here(&self) -> bool {
        self.away == 0
    }
    /// What its pages are known by. Nothing, until it's signed.
    pub(crate) fn same(&self) -> Option<Print> {
        Some(Print::from_bytes(self.same.as_deref()?.try_into().ok()?))
    }
    /// Why its pages aren't all here, in one word. Nothing, if they are.
    pub(crate) fn away(&self) -> &'static str {
        ["", "coming", "asleep"].get(self.away as usize).copied().unwrap_or("")
    }
    pub(super) fn read(r: &Row) -> rusqlite::Result<Work> {
        let number: Option<u32> = r.get(26)?;
        Ok(Work {
            id: r.get(0)?,
            title: r.get(1)?,
            series: r.get(2)?,
            pages: r.get::<_, i64>(3)? as u64,
            bytes: r.get::<_, i64>(4)? as u64,
            spot: r.get(5)?,
            release: r.get::<_, Option<_>>(6)?.map(Print::from_bytes),
            cover: r.get::<_, Option<_>>(7)?.map(Print::from_bytes),
            leftward: r.get(8)?,
            at: At { page: r.get(9)?, done: r.get(10)? },
            name: r.get(11)?,
            date: r.get(12)?,
            label: match number {
                Some(n) => format!("Chapter {}", crate::chapter::shown(n)),
                None => r.get(13)?,
            },
            front: if number.is_some() { String::new() } else { r.get(14)? },
            volume: r.get(15)?,
            number: number.or(r.get(16)?),
            revision: r.get(17)?,
            maker: r.get(18)?,
            lang: r.get(19)?,
            chapter: r.get(20)?,
            same: r.get(21)?,
            seen: r.get(22)?,
            away: r.get(23)?,
            by: r.get(24)?,
            was: r.get(25)?,
            fix: Fix::default(),
        })
    }
}
pub(super) fn bytes(path: &Path) -> &[u8] {
    path.as_os_str().as_bytes()
}
pub(super) fn path<'a>(r: &'a Row, at: usize) -> rusqlite::Result<&'a Path> {
    Ok(Path::new(OsStr::from_bytes(r.get_ref(at)?.as_blob()?)))
}
