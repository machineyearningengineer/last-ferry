//! Signs the shelf, so anybody who copies it can check it.
use crate::{
    R, coming, disk, parts, scan,
    shelf::{Shelf, Work, named, same},
};
use ferry_core::{
    Print, SecretKey,
    format::{Item, Latest, Library, Release},
    list,
    verdict::next_number,
};
use std::{collections::HashSet, path::Path, thread, time::SystemTime};

/// How many are signed before they're written down.
const SOME: usize = 64;
/// What a shelf is called until you name it.
pub(crate) const UNNAMED: &str = "My shelf";

/// Signs each of these, on every core. It's the slowest part of adding a big folder. They come back in the same order.
fn seal_all(all: Vec<&Release>, key: &SecretKey) -> R<Vec<Option<Vec<u8>>>> {
    let cores = thread::available_parallelism().map_or(4, |n| n.get());
    thread::scope(|s| {
        let some = |some| s.spawn(move || Vec::from_iter(<[&Release]>::iter(some).map(|r| list::seal(*r, key).ok())));
        let hands: Vec<_> = all.chunks(all.len().div_ceil(cores).max(1)).map(some).collect();
        let done = hands.into_iter().map(|h| h.join().map_err(|_| "signing was cut off".into()));
        done.collect::<R<Vec<_>>>().map(|all| all.into_iter().flatten().collect())
    })
}
/// Signs it again as whoever you are here, under the name it has.
pub(crate) fn refresh(shelf: &Shelf, home: &Path) -> R<()> {
    noted(shelf, home, None).map(drop)
}
/// The same. If it signs a fix, `note` says what was fixed.
pub(crate) fn noted(shelf: &Shelf, home: &Path, note: Option<&str>) -> R<u64> {
    signed(shelf, &disk::key(home)?, &shelf.own("name")?.unwrap_or(UNNAMED.into()), note)
}
/// Signs what's new, and one shelf that points at everything. A publisher's own seal is passed on untouched. If nothing
/// changed since last time, this does nothing.
pub(crate) fn publish(shelf: &Shelf, key: &SecretKey, name: &str) -> R<()> {
    signed(shelf, key, name, None).map(drop)
}
fn signed(shelf: &Shelf, key: &SecretKey, name: &str, note: Option<&str>) -> R<u64> {
    let _turn = shelf.scan_turn()?;
    shelf.complete()?;
    let (by, mut noted) = (key.public(), 0);
    let mut change = shelf.begin()?;
    loop {
        let some = shelf.unsigned(SOME)?;
        if some.is_empty() {
            break;
        }
        let full = some.len() == SOME;
        noted += sign_some(shelf, key, some, note)?;
        if full {
            // Leave the series unchecked until we know all its pages. The last turn publishes both lists together.
            change.finish()?;
            thread::sleep(crate::shelf::GAP);
            change = shelf.begin()?;
        }
    }
    // Only now is it known whose pages these are, so only now is it known what's private.
    shelf.let_go()?;
    shelf.veil()?;
    let own = |field, value: &str| shelf.own(field).map(|kept| kept.as_deref() == Some(value));
    // A new key signs everything again, so people hear that the old one was replaced.
    let signer = format!("{by} {} scoped", key.lock());
    if !own("signer", &signer)? || !own("changed", "0")? || !own("name", name)? || shelf.own("newest")?.is_none() {
        let all = shelf.items()?;
        // Once there are two there always are, or your own devices would be shown an older number.
        let two = all.iter().any(|one| one.private) || shelf.own(&named(true, "newest"))?.is_some();
        let shown = all.iter().filter(|one| !one.private).map(|one| one.item.clone()).collect();
        let fresh = put(shelf, key, name, false, shown, false)?;
        if two {
            put(shelf, key, name, true, all.into_iter().map(|one| one.item).collect(), fresh)?;
        }
        shelf.set("name", name)?;
        shelf.set("changed", "0")?;
        shelf.set("signer", &signer)?;
    }
    change.commit()?;
    Ok(noted)
}

/// Signs a few works, as part of a bigger change. Says how many of them got the note.
fn sign_some(shelf: &Shelf, key: &SecretKey, some: Vec<Work>, note: Option<&str>) -> R<u64> {
    let (by, mut noted, mut new, mut had) = (key.public(), 0, vec![], HashSet::new());
    for w in some {
        let w = shelf.before(w)?;
        if !had.insert(w.id) {
            continue;
        }
        let found = shelf.pages_of(w.id)?;
        let files = found.iter().map(|f| f.page()).collect();
        let mut release = Release {
            by,
            title: w.title.clone(),
            number: 1,
            replaces: None,
            note: None,
            was: shelf.changed_from(&found, by)?,
            docks: vec![],
            files,
            about: shelf.told_by(w.id)?,
        };
        let was = shelf.number(&w, &mut release, note)?;
        noted += u64::from(note.is_some() && was.is_some() && release.note.is_some());
        new.push((w, was, found, release));
    }
    let sealed = seal_all(new.iter().map(|(.., release)| release).collect(), key)?;
    for ((work, was, found, release), raw) in new.into_iter().zip(sealed) {
        // A release we cannot sign stays on the shelf without being shared.
        shelf.sign(work.id, &found, by, release.was.as_ref().map(|was| was.from), raw.as_deref())?;
        shelf.numbered(&work, release, was)?;
        // You had these pages all along, or just added them, so there's nothing left to fetch.
        for listed in shelf.asleep_like(&same(found.iter().map(|f| f.print)))? {
            coming::Note::open(&shelf.root, listed).map(|note| coming::drop(shelf, &note)).transpose()?;
        }
    }
    Ok(noted)
}
/// Signs comics that were just written down, as part of the same change, so they open as soon as they're on the shelf.
/// Only in the first look at a folder, and nobody else can see them until it's over. Later on, one that was renamed has to
/// wait until its old name is forgotten, or it wouldn't be a fix of it. The rest waits for [`publish`] too: a folder of
/// pictures may be half read, and a second try has to know the first.
pub(crate) fn early(shelf: &Shelf, key: &SecretKey, files: &[&Path]) -> R<()> {
    if shelf.looked()? {
        return Ok(());
    }
    shelf.hold()?;
    shelf.settle()?; // each has to be in its chapter, beside its other tries
    let new = files.iter().filter(|at| scan::archive(at)).filter_map(|at| shelf.early_in(at).transpose());
    sign_some(shelf, key, new.collect::<R<_>>()?, None).map(drop)
}

/// Signs one of your two shelves, and says whether it had to. If it says what it said last time it's left alone, so people you
/// invited can't tell that something private came or went. `all` of it always has the later number, so somebody you invited who
/// becomes one of your devices only moves forward.
fn put(shelf: &Shelf, key: &SecretKey, name: &str, all: bool, items: Vec<Item>, fresh: bool) -> R<bool> {
    let by = key.public();
    let id = match shelf.own("shelf id")? {
        Some(id) => Print::read(&id).ok_or("The saved shelf identifier is damaged")?,
        None => {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).map_err(|_| "Could not name this shelf")?;
            let id = Print::from_bytes(bytes);
            shelf.set("shelf id", &id.to_string())?;
            id
        }
    };
    let said = Print::of(&serde_json::to_vec(&(&items, name, by.to_string(), key.lock(), id))?).to_string();
    let was = [shelf.own(&named(all, "said"))?, shelf.own(&named(all, "newest"))?];
    if !fresh && was[0].as_ref() == Some(&said) && was[1].is_some() {
        return Ok(false);
    }
    let last = shelf.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
    let number = next_number(last, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs());
    let (items, parts) = in_parts(shelf, all, items)?;
    let raw = list::seal(&Library { by, name: name.into(), number, items, parts }, key)?;
    let now = Latest { shelf: Some(id), by, number, list: Print::of(&raw) };
    shelf.set(&named(all, "library"), std::str::from_utf8(&raw)?)?;
    shelf.set(&named(all, "newest"), std::str::from_utf8(&list::seal(&now, key)?)?)?;
    shelf.set(&named(all, "list"), &now.list.to_string())?;
    shelf.set(&named(all, "said"), &said)?;
    shelf.set("number", &number.to_string())?;
    Ok(true)
}
/// A long shelf is kept in parts, so somebody who has the last one only asks for what changed.
fn in_parts(shelf: &Shelf, all: bool, items: Vec<Item>) -> R<(Vec<Item>, Option<Vec<Print>>)> {
    if items.len() <= parts::SHORT {
        shelf.keep_parts(all, &[])?;
        return Ok((items, None));
    }
    let cut: Vec<_> = parts::cut(&items)?.into_iter().map(|raw| (Print::of(&raw), raw)).collect();
    shelf.keep_parts(all, &cut)?;
    Ok((vec![], Some(cut.into_iter().map(|(print, _)| print).collect())))
}
