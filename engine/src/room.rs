//! Making room: a chapter leaves this device while another of your devices keeps it. It stays on the shelf, and comes
//! back when you open it.
//!
//! Two devices could each let go because the other one has it, and then nobody would. So a device says it doesn't have a
//! chapter any more before it asks. research/proofs/Room.tla shows why that's enough for any number of them.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{many, unhex},
    coming::{self, Note},
    gone,
    line::Line,
    ours::{self, Device},
    page,
    scan::{self, Look},
    shelf::{Shelf, Stamp, Work},
    size, whoami,
};
use ferry_core::{Have, Print, format::Release, http::Thing, list};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn mark(release: &Print) -> String {
    format!("leaving {release}")
}
/// Whether this device is letting go of it, so nobody should count on it being here.
pub(crate) fn leaving(shelf: &Shelf, release: &Print) -> R<bool> {
    Ok(shelf.own(&mark(release))?.is_some())
}

/// Another of your devices, and the link to it.
struct Other {
    link: String,
    line: Line,
}
impl Other {
    /// Whether every page of it is there right now.
    fn has(&mut self, release: &Print, pages: usize) -> bool {
        let bits = self.line.get(Thing::Have(*release), pages.div_ceil(8) as u64);
        bits.ok().and_then(|bits| Have::read(&bits, pages)).is_some_and(|have| have.count() == pages)
    }
}
/// Only your own devices count. Anybody else can go dark.
fn others(shelf: &Shelf, home: &Path) -> R<Vec<Other>> {
    let (me, mut all) = (whoami::device(home)?, vec![]);
    let Some(ours) = ours::ours(home)? else { return Ok(all) };
    for (key, _) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        if let Some(link) = shelf.said_of(key.as_bytes(), "ferry")? {
            all.push(Other { line: Device::at(&link, &ours)?.0, link });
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
    scan::scan(&shelf, Look::New, None)?;
    let works = meant(&shelf, id)?;
    if a.yes("everywhere") {
        return gone::everywhere(a, &shelf, &works);
    }
    let (mut others, mut gone, mut bytes, mut kept) = (others(&shelf, a.home)?, 0, 0, vec![]);
    for work in works.iter().filter(|w| w.here()) {
        match let_go(&shelf, work, &mut others)? {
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
fn let_go(shelf: &Shelf, work: &Work, others: &mut [Other]) -> R<Option<&'static str>> {
    let files = shelf.files_of(work.id)?;
    let Some(release) = work.release else {
        return Ok(Some("it has never been shared, so nobody else can have it"));
    };
    let [at] = files.as_slice() else {
        return Ok(Some("it's loose pictures, and Ferry couldn't put them back the way they were"));
    };
    // A file with its list inside can be made again from its pages. Anything else is yours, and it may be the only one.
    let Some(raw) = shelf.seal_in(at)? else { return Ok(Some("you added it yourself, so only you can delete it")) };
    let list: Release = list::open_claimed(&raw)?;
    shelf.set(&mark(&release), "1")?;
    let from = others.iter_mut().find_map(|o| o.has(&release, list.files.len()).then(|| o.link.clone()));
    let done = from.map_or(Ok(Some("none of your other devices that can be reached has all of it")), |from| {
        let (by, title, series) = (list.by, work.title.clone(), work.series.clone());
        away(shelf, at, Note { release, by, from, title, series, turn: 0, asleep: true }, &raw, &list)
    });
    shelf.unset(&mark(&release))?;
    done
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
        return Ok(Some("its file is being changed"));
    }
    // A series still needs its cover.
    let cover = list.files.first().and_then(|p| Some((p.print, page::local(shelf, &p.print)?)));
    shelf.unfollow()?;
    fs::remove_file(at)?;
    at.parent().filter(|dir| dir != root).map(fs::remove_dir); // only if nothing's left in it
    note.save(root, raw)?;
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
