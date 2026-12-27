//! Making room: a chapter leaves this device while another of your devices keeps it. It stays on the shelf, and comes
//! back when you open it.
//!
//! Two devices could each let go because the other one has it, and then nobody would. So a device says it doesn't have a
//! chapter any more before it asks, and one that isn't finished here never counts as all of it. research/proofs/Room.tla
//! shows why that's enough for four devices and one chapter, if each has its own folder. `alone` looks for the ones that
//! don't. Whenever something can't be known for sure, the chapter stays.
use crate::{
    R, about,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    alone::{PLACE, alone},
    answers::{many, now, unhex},
    coming::{self, Note},
    devices::{DAY, LOOKS},
    disk::{self, Bytes},
    gone, keeping,
    line::Line,
    ours::{self, Device},
    page,
    scan::{self, Look},
    shelf::{Shelf, Stamp, Work},
    size, whoami,
};
use ferry_core::{
    Have, Print,
    archive::{self, SEAL, Source},
    format::Release,
    http::Thing,
    list, name,
};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs::{self, File, TryLockError},
    io::ErrorKind,
    path::{Path, PathBuf},
};

fn mark(release: &Print) -> String {
    format!("{LEAVING}{release}")
}
const LEAVING: &str = "leaving ";
/// Held for as long as this shelf makes room, by one program at a time. The computer lets go of it when that program ends,
/// however it ends, so a mark that nobody holds this for was left behind.
fn turn(shelf: &Shelf) -> String {
    format!("{}-leaving", shelf.folder())
}
/// Whether this device is letting go of it, so nobody should count on it being here.
pub(crate) fn leaving(shelf: &Shelf, home: &Path, release: &Print) -> R<bool> {
    if shelf.own(&mark(release))?.is_none() {
        return Ok(false);
    }
    let held = match File::open(home.join(turn(shelf)).with_extension("lock")) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        held => held?,
    };
    match held.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}
/// Whether somebody may count on all of it being here: its own files are, and not only its pages somewhere else. One of
/// your own devices may delete its copy because of this, so for them (`ours`) it also can't be a file they have too.
pub(crate) fn counts(shelf: &Shelf, home: &Path, release: &Print, ours: bool) -> R<bool> {
    let Some(work) = shelf.work_of(release)?.filter(Work::here) else { return Ok(false) };
    let files = shelf.files_of(work.id)?;
    if files.is_empty() || files.iter().any(|at| !matches!(changing(shelf, at), Ok(false))) {
        return Ok(false);
    }
    Ok(!ours
        || (!older(shelf, home)? && alone(shelf, home, &files, false).is_ok_and(|seen| !seen.iter().any(|s| s.lately))))
}
/// The day a device last said this about itself.
fn day(shelf: &Shelf, key: &str, what: &str) -> R<Option<u64>> {
    Ok(shelf.said_of(key.as_bytes(), what)?.and_then(|day| day.parse().ok()))
}
/// Whether a device looks for others in its folder. One that went back to an older Ferry goes on saying when it was on, but
/// not that it looks.
fn looks(shelf: &Shelf, key: &str) -> R<bool> {
    let (looks, on) = (day(shelf, key, LOOKS)?, day(shelf, key, "on")?);
    Ok(looks.is_some_and(|looks| on.is_none_or(|on| looks >= on)))
}
/// Whether one of your devices was on in the last 30 days with an older Ferry, as far as anybody told us. That one can't
/// tell that its folder is ours too, and it may be the one that asks.
fn older(shelf: &Shelf, home: &Path) -> R<bool> {
    let (me, today) = (whoami::device(home)?, now() / DAY);
    for (key, _) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        if looks(shelf, &key)? {
            continue;
        }
        let on = day(shelf, &key, "on")?;
        let last = match on.filter(|on| *on <= today) {
            Some(on) => on,
            None => noticed(shelf, &key, on, today)?,
        };
        if last + 30 >= today {
            return Ok(true);
        }
    }
    Ok(false)
}
/// The day we first heard this, for a device that never said when it was on, or said a day that hasn't come. By our own
/// clock, so it doesn't count as on for ever.
fn noticed(shelf: &Shelf, key: &str, on: Option<u64>, today: u64) -> R<u64> {
    let (name, said) = (format!("noticed {key}"), on.map_or("never".into(), |on| on.to_string()));
    let known = shelf.own(&name)?.and_then(|was| {
        let (heard, day) = was.split_once(' ')?;
        day.parse::<u64>().ok().filter(|day| heard == said && *day <= today)
    });
    if let Some(day) = known {
        return Ok(day);
    }
    shelf.set(&name, &format!("{said} {today}"))?;
    Ok(today)
}

/// Another of your devices, and the link to it.
struct Other {
    key: String,
    link: String,
    line: Line,
}
impl Other {
    /// Whether every page of it is there right now.
    fn has(&mut self, release: &Print, list: &Release) -> bool {
        let pages = list.files.len();
        let bits = self.line.get(Thing::Have(*release), pages.div_ceil(8) as u64);
        let all = bits.ok().and_then(|bits| Have::read(&bits, pages)).is_some_and(|have| have.count() == pages);
        // An older Ferry says that without looking at its disk, so one page has to come and be right. One from the middle,
        // because many chapters can start or end with the same page. It can still send one it only kept for a cover.
        let page = list.files.get(pages / 2).filter(|_| all);
        page.is_some_and(|p| self.line.get(Thing::File(p.print), p.bytes).is_ok_and(|b| Print::of(&b) == p.print))
    }
}
/// Only your own devices count. Anybody else can go dark. An older Ferry can't tell that its folder is ours too, so it
/// doesn't count either.
fn others(shelf: &Shelf, home: &Path) -> R<Vec<Other>> {
    let (me, mut all) = (whoami::device(home)?, vec![]);
    let Some(ours) = ours::ours(home)? else { return Ok(all) };
    for (key, _) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        if let Some(link) = shelf.said_of(key.as_bytes(), "ferry")?.filter(|_| matches!(looks(shelf, &key), Ok(true))) {
            all.push(Other { line: Device::at(&link, &ours)?.0, key, link });
        }
    }
    Ok(all)
}

pub(crate) const REMOVE: Action = Action {
    name: "remove",
    says: "Make room on this device. The chapter stays on the shelf and comes back when you open it, because another of your devices has it. If none has, it stays",
    needs: &[
        Need { name: "id", kind: Kind::Text, must: true, says: "A `release`, or the `id` of a series for all of it" },
        may(
            "everywhere",
            Kind::Yes,
            "Take it off the shelf on all your devices instead. `undo` brings it back for 30 days",
        ),
    ],
    does: Does::Changes,
    run: remove,
};
/// What `id` means: a chapter, or everything in a series.
pub(crate) fn meant(shelf: &Shelf, id: &str) -> R<Vec<Work>> {
    // A series can have an id that looks like a release, if its folder's name is just that long.
    Ok(match Print::read(id).map(|release| shelf.work_of(&release)).transpose()?.flatten() {
        Some(work) => vec![work],
        None => {
            unhex(id).map(|at| shelf.series_at(&at)).transpose()?.flatten().map_or(Ok(vec![]), |s| shelf.all_in(&s))?
        }
    })
}
/// Works that have the same pages as something `id` means. If it leaves all your devices, so do they.
pub(crate) fn twins(shelf: &Shelf, id: &str) -> R<Vec<Work>> {
    let works = meant(shelf, id)?;
    let mut seen: BTreeSet<i64> = works.iter().map(|w| w.id).collect();
    let mut twins = vec![];
    for same in works.iter().filter_map(Work::same) {
        twins.extend(shelf.like(&same)?.into_iter().filter(|w| seen.insert(w.id)));
    }
    Ok(twins)
}
/// What `remove` would take away: the pages, and every file here that has them. A chapter that's only listed has no file to
/// lose, and one that leaves becomes just that.
pub(crate) fn stands(shelf: &Shelf, id: &str, everywhere: bool) -> R<BTreeSet<String>> {
    let mut works = meant(shelf, id)?;
    if everywhere {
        works.extend(twins(shelf, id)?);
    }
    let mut all = BTreeSet::new();
    for work in works {
        let what = work.same().map_or_else(|| format!("{} {}", work.id, work.title), |same| same.to_string());
        if work.here() {
            all.extend(shelf.files_of(work.id)?.iter().map(|at| format!("{what} {}", at.display())));
        }
        all.insert(what);
    }
    Ok(all)
}
fn remove(a: &Asked) -> R<Answer> {
    let (shelf, id) = (a.shelf()?, a.text("id").ok_or("Remove what? It needs a `release`, or the `id` of a series")?);
    scan::plugged(&shelf)?;
    let _turn = disk::turn(a.home, &turn(&shelf))?;
    shelf.unset_all(LEAVING)?;
    scan::scan(&shelf, Look::New, None)?;
    let works = meant(&shelf, id)?;
    if a.yes("everywhere") {
        keeping::forget_series(a.home, &shelf, id)?; // or the rest of it would still come
        return gone::everywhere(a, &shelf, &works);
    }
    let (mut others, mut gone, mut bytes, mut kept) = (others(&shelf, a.home)?, 0, 0, vec![]);
    let none = if older(&shelf, a.home)? { OLDER } else { NONE };
    for work in works.iter().filter(|w| w.here()) {
        match let_go(&shelf, a.home, work, &mut others, none)? {
            None => (gone, bytes) = (gone + 1, bytes + work.bytes),
            Some(why) => {
                kept.push(json!({ "title": work.title, "release": work.release.map(|r| r.to_string()), "why": why }))
            }
        }
    }
    let mut text = match (gone, kept.is_empty()) {
        (0, true) => "It isn't on this device, so there's nothing to remove".into(),
        (0, false) => "Nothing was removed".to_string(),
        _ => format!("Removed {} from this device, {}. Opening one brings it back", many(gone, "chapter"), size(bytes)),
    };
    for k in &kept {
        text += &format!("\n  {} stays: {}", k["title"].as_str().unwrap_or(""), k["why"].as_str().unwrap_or(""));
    }
    Ok(Answer { well: kept.is_empty(), ..Answer::new(json!({ "removed": gone, "bytes": bytes, "kept": kept }), text) })
}
/// Takes one chapter off this disk if it can come back, or says why it has to stay.
fn let_go(shelf: &Shelf, home: &Path, work: &Work, others: &mut [Other], none: &'static str) -> R<Option<String>> {
    let stays = |why: &str| Ok(Some(why.to_string()));
    let files = shelf.files_of(work.id)?;
    let Some(release) = work.release else {
        return stays("it has never been shared, so nobody else can have it");
    };
    let [at] = files.as_slice() else {
        return stays("it's loose pictures, and Ferry couldn't put them back the way they were");
    };
    // A file with its list inside can be made again from its pages. Anything else is yours, and it may be the only one.
    let Some(raw) = shelf.seal_in(at)? else { return stays("you added it yourself, so only you can delete it") };
    let list: Release = list::open_claimed(&raw)?;
    let was = Stamp::of(&fs::metadata(at)?);
    if !matches!(untouched(shelf, at, &raw, &list), Ok(true)) {
        return stays("something in its file was added or changed since it came, and that wouldn't come back");
    }
    let Ok(seen) = alone(shelf, home, &files, true) else { return stays(UNSURE) };
    if let Some(s) = seen.iter().find(|s| s.lately) {
        return Ok(Some(shared(&s.dir)));
    }
    // One whose number is here may have been off since, so its copy may still be this one.
    let used = |key: &str| seen.iter().find(|s| s.number == key);
    let none = others.iter().find_map(|o| used(&o.key)).map_or(none.into(), |s| left(&s.dir, none));
    let mut others = others.iter_mut().filter(|o| used(&o.key).is_none());
    shelf.set(&mark(&release), "1")?;
    let from = others.find_map(|o| o.has(&release, &list).then(|| (o.key.clone(), o.link.clone())));
    let done = from.map_or(Ok(Some(none)), |(key, from)| {
        // That took a while. The other one said its number is in its folder before it said yes, so now it can be seen.
        let Ok(seen) = alone(shelf, home, &files, true) else { return stays(UNSURE) };
        if let Some(s) = seen.iter().find(|s| s.lately || s.number == key) {
            return Ok(Some(shared(&s.dir)));
        }
        if Stamp::of(&fs::metadata(at)?) != was {
            return stays(CHANGING);
        }
        let (by, title, series) = (list.by, work.title.clone(), work.series.clone());
        away(shelf, at, Note { release, by, from, title, series, turn: 0, asleep: true }, &raw, &list)
            .map(|why| why.map(String::from))
    });
    shelf.unset(&mark(&release))?;
    done
}
const CHANGING: &str = "its file is being changed";
const UNSURE: &str = "Ferry couldn't check whether another of your devices uses this same folder";
const NONE: &str = "none of your other devices that can be reached can promise it has all of it. One can't if it has an older Ferry, if it can't write to its comics folder, or if another device uses that folder too";
const OLDER: &str = "none of your other devices that can be reached can promise it has all of it. While one of them has an older Ferry, none can. Update that one, or wait until it hasn't been on for 30 days";
fn shared(dir: &Path) -> String {
    format!("another of your devices may be using {}, and then this is its copy too. {}", dir.display(), moved(dir))
}
/// The others were asked too, so it also says why they may have said no.
fn left(dir: &Path, none: &str) -> String {
    let (used, moved) = (dir.display(), moved(dir));
    format!(
        "one of your other devices has used {used}, so its copy may be this one. {moved}. Apart from that one, {none}"
    )
}
/// What to do if devices really stopped sharing a folder. A program that keeps two folders the same would delete the numbers
/// in both, and then each could count on the other.
fn moved(dir: &Path) -> String {
    let at = dir.join(PLACE);
    format!("Only if no other device uses that folder, and no program copies it anywhere else, delete {}", at.display())
}

/// Whether a file is just what Ferry makes from that list, so making it again brings all of it back. A page, a note or
/// anything else that somebody put in it would be lost.
fn untouched(shelf: &Shelf, at: &Path, raw: &[u8], list: &Release) -> R<bool> {
    let pages = shelf.pages(at)?;
    let ours = list.files.iter().enumerate().map(|(n, p)| (format!("{:04}.{}", n + 1, p.kind.ending()), p.print));
    if !ours.eq(pages.into_iter().map(|p| (p.name, p.print))) {
        return Ok(false);
    }
    let file = File::open(at)?;
    let from = Bytes(&file, file.metadata()?.len());
    // A note about the whole file comes after these last bytes, so then they aren't last.
    let ends = from.read(from.size().saturating_sub(22), 22).is_some_and(|end| end.starts_with(b"PK\x05\x06"));
    let inside = archive::list(&from)?;
    let one = |name: &str| inside.iter().find(|e| e.name == name).map(|e| e.bytes(&from)).transpose();
    // What was read just after it was written may have changed without a trace, so then the pages are read again.
    if shelf.stamp(at)?.is_none_or(|was| was.changed == -1) {
        for (n, p) in list.files.iter().enumerate() {
            let page = one(&format!("{:04}.{}", n + 1, p.kind.ending()))?;
            if page.is_none_or(|b| Print::of(&b) != p.print) {
                return Ok(false);
            }
        }
    }
    // The name it had when it came: what its publisher called it, or what its file is still called.
    let title = at.file_stem().unwrap_or_default().to_string_lossy();
    let said = one(about::INSIDE)?.unwrap_or_default();
    let known = [name::clean(&list.title).as_str(), &*title].iter().any(|t| about::inside(list, t).as_bytes() == said);
    Ok(ends && known && inside.len() == list.files.len() + 2 && one(SEAL)?.is_some_and(|seal| seal == raw))
}
/// Whether a file isn't what it was when we read it.
pub(crate) fn changing(shelf: &Shelf, at: &Path) -> R<bool> {
    let now = Stamp::of(&fs::metadata(at)?);
    Ok(shelf.stamp(at)?.is_none_or(|was| was.size != now.size || (was.changed != -1 && was != now)))
}
/// The file goes, and its list takes its place. If the plug is pulled between the two, the next `sync` lists it again.
fn away(shelf: &Shelf, at: &PathBuf, note: Note, raw: &[u8], list: &Release) -> R<Option<&'static str>> {
    let root = &shelf.root;
    if changing(shelf, at)? {
        return Ok(Some(CHANGING));
    }
    // A series still needs its cover.
    let cover = list.files.first().and_then(|p| Some((p.print, page::local(shelf, &p.print)?)));
    shelf.unfollow()?;
    fs::remove_file(at)?;
    at.parent().filter(|dir| dir != root).map(fs::remove_dir); // only if nothing's left in it
    note.save(shelf, raw)?;
    if let Some((print, bytes)) = cover {
        coming::keep(root, &print, &bytes)?;
    }
    let list = note.at(root);
    let change = shelf.begin()?;
    shelf.forget(at)?;
    shelf.save(&list, Stamp::of(&fs::metadata(&list)?), &coming::open(&list)?)?;
    change.commit()?;
    Ok(None)
}
