//! Move only the files we recorded. A retry uses the same numbered locations.
use super::{Kept, PLACE, Print, R, RESCAN, Shelf, Stamp, coming, fs, place, today};
use crate::shelf::numbered;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    collections::HashMap,
    io,
    path::{Component, Path, PathBuf},
};

fn moved(from: &Path, to: &Path) -> io::Result<()> {
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(Into::into)
}

/// Off the shelf, and into the hidden folder.
pub(super) fn put(shelf: &Shelf, same: &Print) -> R<Vec<(PathBuf, Option<Stamp>)>> {
    let (root, mut all, mut lists) = (&shelf.root, vec![], vec![]);
    for work in shelf.like(same)? {
        if work.here() {
            for at in shelf.files_of(work.id)? {
                let was = Some(shelf.stamp(&at)?.ok_or("the file changed while it was being removed")?);
                lists.push((at.clone(), was));
                all.push((at, was));
            }
        } else if let Some(note) = work.release.and_then(|p| coming::Note::open(root, p)) {
            let list = note.at(root);
            all.extend(list.parent().map(|at| (at.to_path_buf(), None)));
            lists.push((list.clone(), shelf.stamp(&list)?));
        }
    }
    if all.is_empty() {
        return Ok(lists);
    }
    let dir = place(root, same);
    let mut kept = Kept::load(&dir)?.unwrap_or(Kept { days: 0, day: today(), was: vec![] });
    let before = kept.was.len();
    let mut slots: HashMap<_, _> = kept.was.iter().cloned().enumerate().map(|(n, p)| (p, n)).collect();
    let mut moves = vec![];
    for (at, was) in &all {
        let path = at.strip_prefix(root)?.to_path_buf();
        let n = *slots.entry(path.clone()).or_insert_with(|| {
            kept.was.push(path);
            kept.was.len() - 1
        });
        let to = dir.join(n.to_string());
        // If the slot is full, anything now at the old path came later.
        if n < before && fs::exists(&to)? {
            continue;
        }
        if fs::exists(at)? {
            moves.push((at, to, was));
        }
    }
    if before != kept.was.len() {
        kept.write(&dir)?;
    }
    for (at, to, was) in moves {
        let now = Stamp::of(&fs::metadata(at)?);
        // A recent scan may have marked the time uncertain. The inode still has to match.
        if let Some(was) = was
            && (was.inode != now.inode || was.size != now.size || (was.changed != -1 && *was != now))
        {
            return Err(format!("{}: its file is being changed", at.display()).into());
        }
        moved(at, &to)?;
        let _ = at.ancestors().skip(1).take_while(|up| up != root).try_for_each(fs::remove_dir); // only empty ones
    }
    Ok(lists)
}
/// Back where they were. Says how many files that is, also if some had moved before a plug was pulled.
pub(super) fn back(shelf: &Shelf, same: &Print) -> R<usize> {
    let (root, dir) = (&shelf.root, place(&shelf.root, same));
    let Some(kept) = Kept::load(&dir)? else { return Ok(0) };
    let files = kept.files(&dir)?;
    // A crash can leave neither a manifest nor a pending move. Keep the scan owed
    // independently, before the first rename, until the whole shelf has been read.
    if shelf.own(RESCAN)?.is_none() {
        shelf.set(RESCAN, "1")?;
    }
    for (at, was) in &files {
        // This was lying on a disk, and it mustn't lead us anywhere else.
        if !was.components().all(|part| matches!(part, Component::Normal(_))) {
            return Err("something in the folder of removed files says it was somewhere odd".into());
        }
        let first = root.join(was);
        let free = |n| if n == 1 { first.clone() } else { numbered(&first, n) };
        // A list that's here already is the same list.
        if at.is_dir() && fs::exists(&first)? {
            if fs::read(at.join("list.json"))? == fs::read(first.join("list.json"))? {
                Discard::read(at)?.remove()?;
                continue;
            }
            return Err("another list is already there".into());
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
    if fs::read_dir(&dir)?.any(|e| !e.is_ok_and(|e| e.file_name() == "about.json")) {
        return Err("there are still files in the folder of removed files".into());
    }
    fs::remove_file(dir.join("about.json"))?;
    fs::remove_dir(&dir)?;
    let _ = fs::remove_dir(root.join(PLACE));
    Ok(kept.was.len())
}
/// Snapshot an explicit deletion before touching anything. Remove directories only
/// when empty, and leave replacements and anything that arrived later alone.
#[derive(Default)]
pub(super) struct Discard {
    files: Vec<(PathBuf, Stamp)>,
    dirs: Vec<PathBuf>,
    pub(super) bytes: u64,
}
impl Discard {
    pub(super) fn read(dir: &Path) -> R<Self> {
        let mut plan = Self::default();
        plan.visit(dir)?;
        Ok(plan)
    }
    fn visit(&mut self, at: &Path) -> R<()> {
        let meta = fs::symlink_metadata(at)?;
        if meta.is_dir() {
            for entry in fs::read_dir(at)? {
                self.visit(&entry?.path())?;
            }
            self.dirs.push(at.to_path_buf());
        } else {
            self.bytes += meta.len();
            self.files.push((at.to_path_buf(), Stamp::of(&meta)));
        }
        Ok(())
    }
    pub(super) fn remove(self) -> R<()> {
        for (path, was) in self.files {
            if Stamp::of(&fs::symlink_metadata(&path)?) != was {
                return Err("a removed file changed before it could be deleted".into());
            }
            fs::remove_file(path)?;
        }
        for dir in self.dirs {
            fs::remove_dir(dir)?;
        }
        Ok(())
    }
    pub(super) fn delete(self, root: &Path, dir: &Path) -> R<()> {
        if let Some(kept) = Kept::read(dir) {
            for (at, _) in kept.files(dir)? {
                if at.is_dir() {
                    coming::toss(root, &at)?;
                }
            }
        }
        self.remove()?;
        let _ = fs::remove_dir(root.join(PLACE));
        Ok(())
    }
}
