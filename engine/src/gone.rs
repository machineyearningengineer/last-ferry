//! Removing something from all your devices, and changing your mind. Each device that hears of it puts its own files in a
//! hidden folder beside the others, and keeps them for thirty days.
//!
//! The days are ones this device was on, counted by itself. So a clock that jumps a year can't empty the folder, and a
//! device that was off all summer still gives you thirty days. research/proofs/Gone.tla checks the whole of it.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need},
    answers::{hex, many, now, unhex},
    coming, room,
    scan::{self, Look},
    shelf::{Shelf, Stamp, Work, numbered},
    sign, size,
};
use ferry_core::Print;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    io::ErrorKind,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path, PathBuf},
};

/// Hidden, and on the same disk, so moving something there takes no room and no time.
const PLACE: &str = ".ferry-removed";
const DAYS: u64 = 30;
/// More than anybody removes in a month.
const MOST: usize = 5000;

fn today() -> u64 {
    now() / (24 * 60 * 60)
}
/// What one folder in there holds: files called 0, 1, 2, and where each of them was.
struct Kept {
    /// How many days it's been here, counting only the ones when Ferry was on.
    days: u64,
    /// The last one it counted.
    day: u64,
    was: Vec<PathBuf>,
}
impl Kept {
    fn read(dir: &Path) -> Option<Kept> {
        let v: Value = serde_json::from_slice(&fs::read(dir.join("about.json")).ok()?).ok()?;
        let path = |v: &Value| Some(PathBuf::from(std::ffi::OsString::from_vec(unhex(v.as_str()?)?)));
        let was = v["was"].as_array()?.iter().map(path).collect::<Option<_>>()?;
        Some(Kept { days: v["days"].as_u64()?, day: v["day"].as_u64()?, was })
    }
    fn write(&self, dir: &Path) -> R<()> {
        let was: Vec<String> = self.was.iter().map(|p| hex(p.as_os_str().as_bytes())).collect();
        let (part, about) =
            (dir.join("about.part"), json!({ "days": self.days, "day": self.day, "was": was }).to_string());
        fs::create_dir_all(dir)?;
        fs::write(&part, about)?;
        Ok(fs::rename(part, dir.join("about.json"))?)
    }
    /// The files that are really in it, and where they go. One that can't be looked at right now isn't gone.
    fn files(&self, dir: &Path) -> R<Vec<(PathBuf, &PathBuf)>> {
        let mut all = vec![];
        for (n, was) in self.was.iter().enumerate() {
            let at = dir.join(n.to_string());
            if fs::exists(&at)? {
                all.push((at, was));
            }
        }
        Ok(all)
    }
}
fn place(root: &Path, same: &Print) -> PathBuf {
    root.join(PLACE).join(same.to_string())
}
mod preview;
pub(crate) use preview::{stands, told, undoes, waiting};
fn everything(root: &Path) -> Vec<(Print, PathBuf)> {
    let names = fs::read_dir(root.join(PLACE)).into_iter().flatten().flatten();
    names.filter_map(|e| Some((Print::read(e.file_name().to_str()?)?, e.path()))).collect()
}
fn moved(from: &Path, to: &Path) -> R<()> {
    // Somebody else may have moved it a moment ago.
    fs::rename(from, to).or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e.into()) })
}

// Reorder once per group, leaving the index free between groups and during every file move.
const BATCH: usize = 128;

/// A finished move, with the old index entries that can now be forgotten.
pub(crate) struct Moved {
    pub(crate) same: Print,
    pub(crate) removed: bool,
    pub(crate) files: Vec<(PathBuf, Option<Stamp>)>,
}

/// Off the shelf, and into the hidden folder.
fn put(shelf: &Shelf, same: &Print) -> R<Vec<(PathBuf, Option<Stamp>)>> {
    let (root, mut all, mut lists) = (&shelf.root, vec![], vec![]);
    for work in shelf.like(same)? {
        if work.here() {
            for at in shelf.files_of(work.id)? {
                if at.exists() && room::changing(shelf, &at)? {
                    return Err(format!("{}: its file is being changed", work.title).into());
                }
                lists.push((at.clone(), shelf.stamp(&at)?));
                all.push(at);
            }
        } else if let Some(note) = work.release.and_then(|p| coming::find(root, &p)) {
            let list = note.at(root);
            all.extend(list.parent().map(Path::to_path_buf));
            lists.push((list.clone(), shelf.stamp(&list)?));
        }
    }
    if all.is_empty() {
        return Ok(lists);
    }
    let dir = place(root, same);
    let mut kept = Kept::read(&dir).unwrap_or(Kept { days: 0, day: today(), was: vec![] });
    let first = kept.was.len();
    kept.was.extend(all.iter().map(|at| at.strip_prefix(root).unwrap_or(at).to_path_buf()));
    kept.write(&dir)?; // first, so everything in there always says where it was
    for (n, at) in all.iter().enumerate() {
        moved(at, &dir.join((first + n).to_string()))?;
        let _ = at.ancestors().skip(1).take_while(|up| up != root).try_for_each(fs::remove_dir); // only empty ones
    }
    Ok(lists)
}
/// Back where they were. Says how many files that is, also if some had moved before a plug was pulled.
fn back(shelf: &Shelf, same: &Print) -> R<usize> {
    let (root, dir) = (&shelf.root, place(&shelf.root, same));
    let Some(kept) = Kept::read(&dir) else { return Ok(0) };
    let files = kept.files(&dir)?;
    for (at, was) in &files {
        // This was lying on a disk, and it mustn't lead us anywhere else.
        if !was.components().all(|part| matches!(part, Component::Normal(_))) {
            return Err("something in the folder of removed files says it was somewhere odd".into());
        }
        let first = root.join(was);
        let free = |n| if n == 1 { first.clone() } else { numbered(&first, n) };
        // A list that's here already is the same list.
        if at.is_dir() && fs::exists(&first)? {
            continue;
        }
        // A name that can't be looked at right now may be somebody's, so this stops and it's tried again later.
        let mut n = 1;
        while fs::exists(free(n))? {
            n += 1;
        }
        let to = free(n);
        to.parent().map(fs::create_dir_all).transpose()?;
        moved(at, &to)?;
    }
    fs::remove_dir_all(&dir)?;
    let _ = fs::remove_dir(root.join(PLACE));
    Ok(kept.was.len())
}
/// Deletes what's in one of them. There's no way back from this on this device.
fn delete(root: &Path, dir: &Path) -> R<()> {
    for (at, _) in Kept::read(dir).iter().flat_map(|kept| kept.files(dir)).flatten().filter(|(at, _)| at.is_dir()) {
        coming::toss(root, &at)?;
    }
    fs::remove_dir_all(dir)?;
    let _ = fs::remove_dir(root.join(PLACE));
    Ok(())
}

/// Does what was heard: moves files away, or back. Then lets go of whatever has been here for thirty days. Something that
/// can't move now is tried again next time.
pub(crate) fn settle(shelf: &Shelf) -> R<()> {
    if scan::plugged(shelf).is_err() {
        return Ok(()); // its drive is away, so what has to move is still written down
    }
    let (mut came, mut why) = (0, None);
    for group in shelf.to_move()?.chunks(BATCH) {
        let mut done = vec![];
        for &same in group {
            let removed = shelf.removed(&same)?;
            let result = if removed {
                put(shelf, &same)
            } else {
                back(shelf, &same).map(|n| {
                    came += n;
                    vec![]
                })
            };
            match result {
                Ok(files) => done.push(Moved { same, removed, files }),
                Err(e) => drop(why.get_or_insert(e)),
            }
        }
        shelf.record_moves(&done)?;
    }
    for (same, dir) in everything(&shelf.root) {
        let Some(mut kept) = Kept::read(&dir) else { continue };
        if !shelf.removed(&same)? {
            came += back(shelf, &same)?;
        } else if kept.day != today() {
            (kept.days, kept.day) = (kept.days + 1, today());
            if kept.days < DAYS { kept.write(&dir)? } else { delete(&shelf.root, &dir)? }
        }
    }
    if came > 0 {
        shelf.unfollow()?; // others may have listed something new in the meantime
        scan::scan(shelf, Look::New, None)?;
    }
    why.map_or(Ok(()), Err)
}

/// How much is in there.
fn weight(at: &Path) -> u64 {
    let Ok(m) = fs::symlink_metadata(at) else { return 0 };
    if !m.is_dir() {
        return m.len();
    }
    fs::read_dir(at).into_iter().flatten().flatten().map(|e| weight(&e.path())).sum()
}

/// `works` leave all your devices. The rest of `remove` only makes room on this one.
pub(crate) fn everywhere(a: &Asked, shelf: &Shelf, works: &[Work]) -> R<Answer> {
    let name = |w: &Work| format!("{}\n{}", w.series.as_deref().unwrap_or_default(), w.title);
    let mut seen = BTreeSet::new();
    let all: Vec<(Print, String)> = works
        .iter()
        .filter_map(|w| Some((w.same()?, name(w))))
        .filter(|(same, _)| seen.insert(same.to_string()))
        .collect();
    if all.is_empty() {
        return Ok(Answer::new(json!({ "removed": 0, "id": null }), "There's nothing here to remove".into()));
    }
    let at = shelf.say_gone(&all)?;
    let done = settle(shelf);
    sign::refresh(shelf, a.home)?;
    let mut text = format!(
        "Removed {} from all your devices. The others hear it when they're next on\nFor {DAYS} days, `ferry undo {at}` brings it back",
        many(all.len() as u64, "chapter")
    );
    let why = done.err().map(|e| e.to_string());
    if let Some(why) = &why {
        write!(text, "\n  Not yet: {why}. It's tried again by itself")?;
    }
    let data = json!({ "removed": all.len(), "id": at.to_string(), "days": DAYS, "why": why });
    Ok(Answer { well: why.is_none(), ..Answer::new(data, text) })
}
pub(crate) const REMOVED: Action = Action {
    name: "removed",
    says: "What you removed from all your devices and can still bring back, the latest first",
    needs: &[],
    does: Does::LooksFurther,
    run: removed,
};
fn removed(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let done = settle(&shelf);
    let since = (now() * 1000).saturating_sub(DAYS * 24 * 60 * 60 * 1000);
    let mut all = shelf.removals(since as i64, MOST)?;
    // A device that was off for a while still has older ones.
    let known: BTreeSet<String> = all.iter().map(|r| r.same.to_string()).collect();
    for (same, _) in everything(&shelf.root).iter().filter(|(same, _)| !known.contains(&same.to_string())) {
        all.extend(shelf.removal_of(same)?);
    }
    all.sort_by_key(|r| std::cmp::Reverse(r.at));
    let (mut text, mut rows) = (String::new(), vec![]);
    for some in all.chunk_by(|a, b| a.at == b.at) {
        let [first, ..] = some else { continue };
        let here: Vec<(PathBuf, Kept)> = some
            .iter()
            .map(|r| place(&shelf.root, &r.same))
            .filter_map(|dir| Kept::read(&dir).map(|kept| (dir, kept)))
            .collect();
        let bytes: u64 = here.iter().map(|(dir, _)| weight(dir)).sum();
        let gone = (now() * 1000).saturating_sub(first.at as u64) / (24 * 60 * 60 * 1000);
        let days = DAYS.saturating_sub(here.iter().map(|(_, kept)| kept.days).max().unwrap_or(gone));
        let title = if some.len() == 1 || first.series.is_empty() { &first.title } else { &first.series };
        write!(text, "{title}, {}: {} left", many(some.len() as u64, "chapter"), many(days, "day"))?;
        writeln!(
            text,
            ", {}\n  ferry undo {}",
            if here.is_empty() { "not on this device".into() } else { size(bytes) },
            first.at
        )?;
        rows.push(json!({
            "id": first.at.to_string(), "title": title, "series": first.series, "chapters": some.len(),
            "days": days, "here": here.len(), "bytes": bytes
        }));
    }
    if rows.is_empty() {
        text = "Nothing was removed in the last month".into();
    }
    done?;
    Ok(Answer::new(json!({ "removed": rows }), text.trim_end().into()))
}
pub(crate) const UNDO: Action = Action {
    name: "undo",
    says: "Bring back something you removed from all your devices, on all of them",
    needs: &[Need { name: "id", kind: Kind::Text, must: true, says: "The `id` from `removed`" }],
    does: Does::Changes,
    run: undo,
};
fn undo(a: &Asked) -> R<Answer> {
    let (shelf, id) = (a.shelf()?, a.text("id").ok_or("Undo what? It needs an `id` from `removed`")?);
    scan::plugged(&shelf)?;
    let all = undoes(&shelf, id)?;
    if all.is_empty() {
        return Err("Nothing was removed with that `id`. `ferry removed` lists them".into());
    }
    let here = all.iter().filter(|r| place(&shelf.root, &r.same).exists()).count();
    shelf.say_gone(&all.iter().map(|r| (r.same, String::new())).collect::<Vec<_>>())?;
    settle(&shelf)?;
    sign::refresh(&shelf, a.home)?;
    let n = |n: usize| many(n as u64, "chapter");
    let text = match all.len() - here {
        0 => format!("{} back on this shelf. Your other devices follow", n(here)),
        rest => {
            format!("{} back here. {} can only come from another device of yours that still has it", n(here), n(rest))
        }
    };
    Ok(Answer::new(json!({ "back": here, "elsewhere": all.len() - here }), text))
}
pub(crate) const EMPTY: Action = Action {
    name: "empty",
    says: "Delete what you removed from all your devices now, instead of after 30 days. Only on this device, and for good",
    needs: &[],
    does: Does::Changes,
    run: empty,
};
fn empty(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    scan::plugged(&shelf)?;
    settle(&shelf)?;
    let all = everything(&shelf.root);
    let bytes: u64 = all.iter().map(|(_, dir)| weight(dir)).sum();
    all.iter().try_for_each(|(_, dir)| delete(&shelf.root, dir))?;
    let text = format!(
        "{} deleted from this device, {}. That can't be undone here",
        many(all.len() as u64, "chapter"),
        size(bytes)
    );
    Ok(Answer::new(json!({ "deleted": all.len(), "bytes": bytes }), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::archive::Writer;

    fn comic(n: u8) -> Vec<u8> {
        let (mut w, mut file) = (Writer::default(), vec![]);
        let page = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[n; 99]].concat();
        file.extend(w.add("1.png", &page).unwrap());
        file.extend(&page);
        file.extend(w.finish().unwrap());
        file
    }
    #[test]
    fn a_replacement_and_an_undo_during_a_group_survive() {
        let base = std::env::temp_dir().join(format!("ferry-gone-race-{}", std::process::id()));
        let (home, root) = (base.join("home"), base.join("shelf"));
        fs::create_dir_all(&root).unwrap();
        let shelf = Shelf::open(&home, &root).unwrap();
        let paths = ["One.cbz", "Two.cbz"].map(|n| root.join(n));
        for (n, at) in paths.iter().enumerate() {
            fs::write(at, comic(n as u8)).unwrap();
        }
        scan::scan(&shelf, Look::New, None).unwrap();
        sign::refresh(&shelf, &home).unwrap();
        let all: Vec<_> = shelf.works(&[], 2).unwrap().into_iter().map(|w| (w.same().unwrap(), w.title)).collect();
        shelf.say_gone(&all).unwrap();
        let done: Vec<_> =
            all.iter().map(|&(same, _)| Moved { same, removed: true, files: put(&shelf, &same).unwrap() }).collect();
        let other = shelf.again(&home).unwrap();
        fs::write(&paths[0], comic(3)).unwrap();
        scan::scan(&other, Look::New, None).unwrap();
        sign::refresh(&other, &home).unwrap();
        let replacement = other.stamp(&paths[0]).unwrap().unwrap();
        other.say_gone(&[(all[1].0, String::new())]).unwrap();
        shelf.record_moves(&done).unwrap();
        assert_eq!(shelf.stamp(&paths[0]).unwrap(), Some(replacement));
        assert_eq!(shelf.to_move().unwrap(), [all[1].0]);
        settle(&shelf).unwrap();
        other.say_gone(&[(all[0].0, String::new())]).unwrap();
        settle(&shelf).unwrap();
        assert_eq!(fs::read(&paths[0]).unwrap(), comic(3));
        assert_eq!(fs::read(&paths[1]).unwrap(), comic(1));
        assert_eq!(fs::read(root.join("One (2).cbz")).unwrap(), comic(0));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn one_stuck_chapter_leaves_only_its_own_move_to_retry() {
        let base = std::env::temp_dir().join(format!("ferry-gone-stuck-{}", std::process::id()));
        let (home, root) = (base.join("home"), base.join("shelf"));
        fs::create_dir_all(&root).unwrap();
        let shelf = Shelf::open(&home, &root).unwrap();
        for n in 0..3 {
            fs::write(root.join(format!("{n}.cbz")), comic(n)).unwrap();
        }
        scan::scan(&shelf, Look::New, None).unwrap();
        sign::refresh(&shelf, &home).unwrap();
        let all: Vec<_> = shelf.works(&[], 3).unwrap().into_iter().map(|w| (w.same().unwrap(), w.title)).collect();
        shelf.say_gone(&all).unwrap();
        let stuck = shelf.to_move().unwrap()[1];
        let dir = place(&root, &stuck);
        fs::create_dir_all(dir.join("about.part")).unwrap();
        assert!(settle(&shelf).is_err());
        assert_eq!(shelf.to_move().unwrap(), [stuck]);
        assert_eq!(shelf.stamps().unwrap().len(), 1);
        fs::remove_dir(dir.join("about.part")).unwrap();
        settle(&shelf).unwrap();
        assert!(shelf.to_move().unwrap().is_empty() && shelf.stamps().unwrap().is_empty());
        shelf.say_gone(&all.iter().map(|w| (w.0, String::new())).collect::<Vec<_>>()).unwrap();
        settle(&shelf).unwrap();
        for n in 0..3 {
            assert_eq!(fs::read(root.join(format!("{n}.cbz"))).unwrap(), comic(n));
        }
        fs::remove_dir_all(&base).unwrap();
    }

    /// Another device says so while this one's drive is away. The files move when it's back.
    #[test]
    fn what_was_heard_while_the_drive_was_away_happens_later() {
        let base = std::env::temp_dir().join(format!("ferry-gone-later-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, root, away) = (base.join("home"), base.join("shelf"), base.join("away"));
        fs::create_dir_all(&root).unwrap();
        for (n, name) in ["One.cbz", "Two.cbz"].iter().enumerate() {
            fs::write(root.join(name), comic(n as u8)).unwrap();
        }
        let shelf = Shelf::open(&home, &root).unwrap();
        scan::scan(&shelf, Look::New, None).unwrap();
        sign::refresh(&shelf, &home).unwrap();
        let same = shelf.works(&[], 1).unwrap()[0].same().unwrap();
        for (name, here) in [("One", 1), ("", 2)] {
            fs::rename(&root, &away).unwrap();
            fs::create_dir(&root).unwrap();
            shelf.say_gone(&[(same, name.into())]).unwrap();
            settle(&shelf).unwrap();
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "nothing is written where the drive should be");
            fs::remove_dir(&root).unwrap();
            fs::rename(&away, &root).unwrap();
            scan::scan(&shelf, Look::New, None).unwrap(); // somebody looks first
            settle(&shelf).unwrap();
            assert_eq!(scan::scan(&shelf, Look::New, None).unwrap().files, here);
            assert_eq!(shelf.removed(&same).unwrap(), !name.is_empty());
            assert!(shelf.to_move().unwrap().is_empty());
        }
        fs::remove_dir_all(&base).unwrap();
    }
    /// Every place the plug can be pulled between hearing of it and being done.
    #[test]
    fn a_pulled_plug_only_makes_it_later() {
        let base = std::env::temp_dir().join(format!("ferry-gone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        for stop in 0..4 {
            let (home, root) = (base.join(format!("home{stop}")), base.join(format!("shelf{stop}")));
            let at = root.join("Low Tide/One.cbz");
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            let (mut w, mut file) = (Writer::default(), vec![]);
            let page = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[stop; 99]].concat();
            file.extend(w.add("1.png", &page).unwrap());
            file.extend(&page);
            file.extend(w.finish().unwrap());
            fs::write(&at, &file).unwrap();
            let shelf = Shelf::open(&home, &root).unwrap();
            scan::scan(&shelf, Look::New, None).unwrap();
            sign::refresh(&shelf, &home).unwrap();
            let same = shelf.works(&[], 1).unwrap()[0].same().unwrap();
            shelf.say_gone(&[(same, "Low Tide\nOne".into())]).unwrap();
            let dir = place(&root, &same);
            let kept = Kept { days: 0, day: today(), was: vec!["Low Tide/One.cbz".into()] };
            if stop > 0 {
                kept.write(&dir).unwrap(); // it said where the file was, and got no further
            }
            if stop > 1 {
                fs::rename(&at, dir.join("0")).unwrap(); // the file went, and the shelf didn't hear
            }
            if stop > 2 {
                scan::scan(&shelf, Look::New, None).unwrap(); // and somebody looked at the folder in between
            }
            settle(&shelf).unwrap();
            assert!(!at.exists() && shelf.like(&same).unwrap().is_empty() && shelf.to_move().unwrap().is_empty());
            // Bringing it back is cut off too: once before anything moved, and once after.
            shelf.say_gone(&[(same, String::new())]).unwrap();
            assert!(!shelf.to_move().unwrap().is_empty() && waiting(&shelf).unwrap().is_empty()); // `empty` leaves it alone
            if stop % 2 == 1 {
                fs::create_dir_all(at.parent().unwrap()).unwrap();
                fs::rename(Kept::read(&dir).unwrap().files(&dir).unwrap()[0].0.clone(), &at).unwrap();
            }
            settle(&shelf).unwrap();
            assert_eq!(fs::read(&at).unwrap(), file, "stopped at {stop}");
            scan::scan(&shelf, Look::New, None).unwrap();
            sign::refresh(&shelf, &home).unwrap();
            assert!(!dir.exists() && !shelf.removed(&same).unwrap() && shelf.like(&same).unwrap().len() == 1);
            // Removed and brought back before anything moved: there's no folder, so there's nothing to delete.
            shelf.say_gone(&[(same, "Low Tide\nOne".into())]).unwrap();
            shelf.say_gone(&[(same, String::new())]).unwrap();
            assert!(!shelf.to_move().unwrap().is_empty() && waiting(&shelf).unwrap().is_empty());
        }
        fs::remove_dir_all(&base).unwrap();
    }
    /// The hidden folder may have come from somebody else, together with the comics.
    #[test]
    fn nothing_comes_back_to_somewhere_else() {
        let base = std::env::temp_dir().join(format!("ferry-gone-odd-{}", std::process::id()));
        let (home, root) = (base.join("home"), base.join("shelf"));
        let (same, dir) = (Print::of(b"x"), place(&root, &Print::of(b"x")));
        for odd in ["../out.cbz", "/tmp/ferry-out.cbz", "a/../../out.cbz"] {
            Kept { days: 0, day: 0, was: vec![odd.into()] }.write(&dir).unwrap();
            fs::write(dir.join("0"), b"y").unwrap();
            let shelf = Shelf::open(&home, &root).unwrap();
            assert!(back(&shelf, &same).is_err() && dir.join("0").exists(), "{odd}");
        }
        fs::remove_dir_all(&base).unwrap();
    }
    /// The disk drops out for a moment, just as something is brought back. A link in a circle can't be looked at either.
    #[test]
    fn a_file_that_cant_be_looked_at_isnt_deleted() {
        let base = std::env::temp_dir().join(format!("ferry-gone-away-{}", std::process::id()));
        let (home, root) = (base.join("home"), base.join("shelf"));
        let (same, dir) = (Print::of(b"x"), place(&root, &Print::of(b"x")));
        Kept { days: 0, day: 0, was: vec!["One.cbz".into()] }.write(&dir).unwrap();
        std::os::unix::fs::symlink("0", dir.join("0")).unwrap();
        let shelf = Shelf::open(&home, &root).unwrap();
        assert!(back(&shelf, &same).is_err() && fs::symlink_metadata(dir.join("0")).is_ok());
        fs::remove_file(dir.join("0")).unwrap();
        fs::write(dir.join("0"), b"y").unwrap();
        assert_eq!((back(&shelf, &same).unwrap(), fs::read(root.join("One.cbz")).unwrap()), (1, b"y".to_vec()));

        // The same, when it's the old name that can't be looked at. Another comic has it by now.
        Kept { days: 0, day: 0, was: vec!["Two.cbz".into()] }.write(&dir).unwrap();
        fs::write(dir.join("0"), b"y").unwrap();
        std::os::unix::fs::symlink("Two.cbz", root.join("Two.cbz")).unwrap();
        assert!(back(&shelf, &same).is_err() && fs::symlink_metadata(root.join("Two.cbz")).unwrap().is_symlink());
        assert_eq!(fs::read(dir.join("0")).unwrap(), b"y", "and it's still in there");
        fs::remove_file(root.join("Two.cbz")).unwrap();
        fs::write(root.join("Two.cbz"), b"z").unwrap();
        back(&shelf, &same).unwrap();
        assert_eq!(["Two.cbz", "Two (2).cbz"].map(|name| fs::read(root.join(name)).unwrap()), [b"z", b"y"]);
        fs::remove_dir_all(&base).unwrap();
    }
}
