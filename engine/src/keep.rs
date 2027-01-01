//! Keeps comics from a server you've connected. Each becomes a file in your folder like any other, and from then on it's
//! checked, mended and synced. What a server only shows you isn't.
//!
//! Your folder is shared with the people you invited, and what's on a server isn't meant for them. So a folder that Ferry
//! makes for it is private before anything is in it, and nothing goes into a folder you already share.
mod files;

use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{hex, keep_free, many},
    chapter,
    copy::{self, room},
    feed::Holds,
    fetch::{Fail, Sent},
    gone, keeping,
    scan::{self, Look},
    servers::{Server, cannot},
    shelf::{Opened, Shelf, same},
    sign,
    wanted::{Odd, Wanted, titled, wanted},
};
use ferry_core::{Print, name};
use files::Files;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsStr,
    fmt::Write as _,
    fs::{self, File},
    io::{Read, Write},
    os::unix::{ffi::OsStrExt, fs::FileExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(crate) const KEEP: Action = Action {
    name: "keep",
    says: "Keep a series from a server you've connected, or one chapter of it. It's private until you share it",
    needs: &[
        Need { name: "at", kind: Kind::Text, must: true, says: "The `at` of the page it's on, from `browse`" },
        may("book", Kind::Text, "Only this one. It's the `book` from `browse`"),
        may("later", Kind::Yes, "Only remember it. `resume` starts, and `coming` says how far it is"),
        may("keep-free", Kind::Number, "Gigabytes of disk to leave alone. 2 unless you say otherwise"),
    ],
    does: Does::Changes,
    run: keep,
};
/// How much arrives before looking again whether the disk has room.
const SOME: usize = 1 << 20;
/// How often to look whether it's still wanted, while a comic arrives.
const LOOK: Duration = Duration::from_millis(250);

/// Whether something on a server is here. Nothing, if it was never kept from there.
pub(crate) fn has(shelf: &Shelf, server: &Server, book: &str) -> R<Option<bool>> {
    let Some(same) = kept(shelf, server, book)? else { return Ok(None) };
    here(shelf, &same).map(Some)
}
/// Which series it's in here, if it's here.
pub(crate) fn place(shelf: &Shelf, server: &Server, book: &str) -> R<Option<Vec<u8>>> {
    let Some(same) = kept(shelf, server, book)? else { return Ok(None) };
    let work = shelf.like(&same)?.into_iter().find(|work| work.here());
    let Some(work) = work else { return Ok(None) };
    shelf.series_of(work.id)?.map_or(Ok(None), |series| shelf.place_of(series.id))
}
pub(crate) fn kept(shelf: &Shelf, server: &Server, book: &str) -> R<Option<Print>> {
    Ok(shelf.own(&format!("kept {}.{book}", server.id))?.and_then(|same| Print::read(&same)))
}
/// Your own copy of a book on a server, and where you are in it.
pub(crate) fn own(shelf: &Shelf, server: &Server, book: &str) -> R<Option<(Value, Value)>> {
    let Some(same) = kept(shelf, server, book)? else { return Ok(None) };
    let work = shelf.like(&same)?.into_iter().find(|w| w.here() && w.release.is_some());
    Ok(work.map(|w| {
        let release = w.release.map(|p| p.to_string());
        (json!(release), json!({ "page": w.at.page, "pages": w.pages, "done": w.at.done }))
    }))
}
fn here(shelf: &Shelf, same: &Print) -> R<bool> {
    Ok(shelf.like(same)?.iter().any(|work| work.here()))
}

#[derive(Default)]
pub(crate) struct Done {
    pub(crate) kept: usize,
    pub(crate) had: usize,
    /// Left out, because you removed them from all your devices.
    pub(crate) gone: usize,
    /// Not something this version can open, or damaged, and why.
    pub(crate) odd: Vec<Odd>,
    /// Where they went.
    pub(crate) places: BTreeMap<String, Vec<u8>>,
}
pub(crate) struct Keeper<'a> {
    pub(crate) shelf: &'a Shelf,
    pub(crate) server: &'a Server,
    pub(crate) home: &'a Path,
    /// Bytes of disk to leave alone.
    pub(crate) free: u64,
    pub(crate) say: &'a dyn Fn(&str),
    /// Only one was asked for.
    pub(crate) one: bool,
    /// What arrived just now, before it's signed.
    pub(crate) new: HashSet<Print>,
    /// Somebody will ask again, so a comic the server can't find isn't given up on.
    pub(crate) again: bool,
    /// Whether it's still wanted.
    pub(crate) go: &'a dyn Fn() -> bool,
    /// Told how much of the one that's arriving is here, from 0 to 1, or nothing if nobody can tell.
    pub(crate) far: &'a dyn Fn(Option<f64>),
}

fn keep(a: &Asked) -> R<Answer> {
    let (server, spot) = Server::find(a.home, a.text("at").unwrap_or(""))?;
    server.require("library.keep")?;
    let only = a.text("book");
    if a.yes("later") {
        return keeping::ask(a, &server, &spot, only);
    }
    let (wanted, odd) = wanted(&server, spot, only)?;
    let mut done = Done { odd, ..Done::default() };
    fs::create_dir_all(a.folder)?;
    let shelf = a.shelf()?;
    let turn = copy::turn(a.home, &shelf.root)?;
    let _ = turn.lock();
    copy::sweep(&shelf.root);
    scan::scan(&shelf, Look::New, None)?;
    sign::refresh(&shelf, a.home)?; // so what's here is known by its pages
    let (server, one, new) = (&server, only.is_some(), HashSet::new());
    let mut keeper = Keeper {
        shelf: &shelf,
        server,
        home: a.home,
        free: keep_free(a),
        say: a.say,
        one,
        new,
        again: false,
        go: &|| true,
        far: &|_| {},
    };
    let mut stopped = None;
    for book in &wanted {
        if let Err(e) = keeper.one(book, &mut done) {
            stopped = Some(e);
            break; // whatever stopped this one would stop the next one too
        }
    }
    sign::refresh(&shelf, a.home)?;
    match stopped {
        Some(e) if done.kept == 0 => Err(e),
        stopped => told(&shelf, server, &done, stopped.map(|e| e.to_string())),
    }
}
fn told(shelf: &Shelf, server: &Server, done: &Done, stopped: Option<String>) -> R<Answer> {
    let (mut says, mut series, mut open) = (vec![], vec![], vec![]);
    for (title, place) in &done.places {
        let private = shelf.series_at(place)?.map_or(Ok(true), |series| shelf.is_private(&series))?;
        series.push(json!({ "title": title, "id": hex(place), "private": private }));
        if !private {
            open.push(title.as_str());
        }
    }
    if done.kept > 0 {
        let names: Vec<_> = done.places.keys().map(String::as_str).collect();
        says.push(format!("Kept {} in {}", many(done.kept as u64, "comic"), names.join(", ")));
        says.push(match open.len() {
            0 => "Only your own devices can see it until you share it".into(),
            _ => format!("You share {}, so the people you invited can see it", open.join(", ")),
        });
    }
    let only = done.kept + done.gone + done.odd.len() == 0 && stopped.is_none();
    match done.had {
        0 => {}
        1 if only => says.push("You already had it".into()),
        had if only => says.push(format!("You already had all {had} of them")),
        had => says.push(format!("You already had {had}")),
    }
    if done.gone > 0 {
        says.push(format!("Left out {}, because you removed them. --book keeps one anyway", done.gone));
    }
    if says.is_empty() {
        says.push("Kept nothing".into());
    }
    let mut text = says.join(". ");
    for (title, why) in &done.odd {
        write!(text, "\n  Not kept: {title}: {why}")?;
    }
    if let Some(why) = &stopped {
        write!(text, "\nThen it stopped. {why}. The same command carries on")?;
    }
    let odd: Vec<_> = done.odd.iter().map(|(title, why)| json!({ "title": title, "why": why })).collect();
    let data = json!({
        "server": server.name, "kept": done.kept, "had": done.had, "removed": done.gone, "series": series,
        "refused": odd, "stopped": stopped
    });
    Ok(Answer { well: stopped.is_none() && done.odd.is_empty(), ..Answer::new(data, text) })
}

impl Keeper<'_> {
    pub(crate) fn one(&mut self, book: &Wanted, done: &mut Done) -> R<()> {
        if let Some(same) = kept(self.shelf, self.server, &book.id)? {
            if here(self.shelf, &same)? {
                done.had += 1;
                return Ok(());
            }
            if !self.one && self.shelf.removed(&same)? {
                done.gone += 1;
                return Ok(());
            }
        }
        self.server.require("library.keep")?;
        let sent = match self.server.line.file(&book.path) {
            Ok(sent) => sent,
            Err(e @ Fail::Nothing) if !self.again => {
                done.odd.push((book.title.clone(), e.to_string()));
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };
        let part = self.shelf.root.join(format!("{}{}.part", copy::PART, std::process::id()));
        let title = titled(sent.name.as_deref(), book);
        self.server.check_title(&title)?;
        let landed = self.arrive(sent, book.pages, &part).and_then(|()| match opened(&part)? {
            Ok(found) => self.land(book, &found, &part, &title, done),
            Err(why) => {
                done.odd.push((book.title.clone(), why));
                Ok(())
            }
        });
        let _ = fs::remove_file(&part); // it has its own name by now, or it isn't wanted
        landed
    }
    /// Saves what's sent, and is sure that's all of it.
    fn arrive(&self, sent: Sent, pages: Option<u32>, part: &Path) -> R<()> {
        let root = &self.shelf.root;
        room(root, sent.bytes.unwrap_or(0), self.free)?;
        let (mut file, mut body, mut some, mut have) = (File::create(part)?, sent.body, vec![0; SOME], 0u64);
        let (mut looked, mut files) = (Instant::now(), Files::default());
        loop {
            if looked.elapsed() > LOOK {
                looked = Instant::now();
                if !(self.go)() {
                    return Err("Nobody wants it any more".into());
                }
            }
            let cut = |_| Fail::Away("The server stopped halfway through a comic".into());
            let n = body.read(&mut some).map_err(cut)?;
            let Some(new) = some.get(..n).filter(|new| !new.is_empty()) else { break };
            have = have.saturating_add(n as u64);
            if have % (SOME as u64 * 16) < n as u64 {
                room(root, sent.bytes.map_or(0, |all| all.saturating_sub(have)), self.free)?;
            }
            file.write_all(new)?;
            // A server that packs a comic as it sends it can't say how big it will be, but it said how many pages it has.
            (self.far)(match (sent.bytes, pages) {
                (Some(all @ 1..), _) => Some((have as f64 / all as f64).min(1.0)),
                (_, Some(all @ 1..)) => Some((f64::from(files.more(new)) / f64::from(all)).min(1.0)),
                _ => None,
            });
        }
        if sent.bytes.is_some_and(|all| all != have) {
            return Err(Fail::Away("The server stopped halfway through a comic".into()).into());
        }
        crate::disk::sync(&file)?;
        if (self.go)() { Ok(()) } else { Err("Nobody wants it any more".into()) }
    }
    /// Gives it its place on the shelf, unless its pages have one.
    fn land(&mut self, book: &Wanted, found: &Opened, part: &Path, title: &str, done: &mut Done) -> R<()> {
        let (shelf, known) = (self.shelf, format!("kept {}.{}", self.server.id, book.id));
        let pages = match &found.sealed {
            Some(sealed) => same(sealed.list.files.iter().map(|page| page.print)),
            None => same(found.pages.iter().map(|page| page.print)),
        };
        if shelf.removed(&pages)? {
            if !self.one {
                shelf.set(&known, &pages.to_string())?;
                done.gone += 1;
                return Ok(());
            }
            // Its old file may still be waiting, and one is enough.
            shelf.say_gone(&[(pages, String::new())])?;
            gone::settle(shelf)?;
            sign::refresh(shelf, self.home)?;
        }
        if here(shelf, &pages)? || !self.new.insert(pages) {
            done.had += 1;
            return shelf.set(&known, &pages.to_string());
        }
        let said = found.about.as_ref().and_then(|about| about.series.first().cloned());
        let series = book.series.clone().or(said).unwrap_or_else(|| chapter::of_which(title));
        let from = format!("{} {}", self.server.id, self.server.name);
        let place = shelf.place_from(&from, &name::clean(&series))?;
        let dir = shelf.root.join(OsStr::from_bytes(&place));
        let shared = shelf.series_at(&place)?.map_or(Ok(false), |series| shelf.is_private(&series).map(|yes| !yes))?;
        if !shared {
            shelf.keep_from(&place, &from)?;
        }
        fs::create_dir_all(&dir)?;
        let to = copy::settle(part, &dir, title)?;
        crate::disk::sync(&File::open(&dir)?)?; // the name survives a power cut too
        scan::add(shelf, &to)?;
        shelf.set(&known, &pages.to_string())?;
        let folder = PathBuf::from(OsStr::from_bytes(&place));
        done.places.insert(folder.file_name().unwrap_or_default().to_string_lossy().into(), place);
        done.kept += 1;
        (self.say)(&format!("  {}", to.strip_prefix(&shelf.root).unwrap_or(&to).display()));
        Ok(())
    }
}
/// What's in it, or why it isn't something to keep. A server can call a file anything, so this looks inside.
fn opened(part: &Path) -> R<Result<Opened, String>> {
    let (file, mut start) = (File::open(part)?, [0; 38]);
    let n = file.read_at(&mut start, 0)?;
    let start = start.get(..n).unwrap_or_default();
    let later = [("Rar!", "a CBR"), ("7z\u{bc}\u{af}", "a CB7"), ("%PDF", "a PDF")];
    let latin = |text: &str| text.chars().map(|c| c as u32 as u8).collect::<Vec<_>>();
    if let Some((_, what)) = later.iter().find(|(first, _)| start.starts_with(&latin(first))) {
        return Ok(Err(cannot(Holds::Later(what)).unwrap_or_default()));
    }
    if start.ends_with(b"mimetype") {
        return Ok(Err(cannot(Holds::Later("an EPUB")).unwrap_or_default()));
    }
    if !start.starts_with(b"PK") {
        return Ok(Err("what the server sent isn't a comic".into()));
    }
    Ok(match scan::unpack(&file, file.metadata()?.len()) {
        Ok(found) if found.pages.is_empty() => Err("there are no pictures in it that Ferry can open".into()),
        Ok(found) => Ok(found),
        Err(e) => Err(e.to_string()),
    })
}
