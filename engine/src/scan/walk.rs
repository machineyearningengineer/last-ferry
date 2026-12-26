//! A folder at a time. When sharing starts, a long wait on one folder needn't hold up all the rest.
use super::{LATER, Stamp, about, disk, holds_pages, is};
use crate::R;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

/// Leave small shelves on one thread. Even at the limit each hand should get at least two folders on average.
const HANDS: usize = 16;

type Files = Vec<(PathBuf, Stamp)>;
pub(super) type Contents = (Files, Files, Vec<PathBuf>);

/// Files we can open, ones a later version might, and the rest. Never follow links.
pub(crate) fn walk(root: &Path) -> R<Contents> {
    folders(root, vec![root.to_path_buf()], Some(1))
}
pub(super) fn together(root: &Path) -> R<Contents> {
    let hands = if disk::spins(root) { 1 } else { thread::available_parallelism().map_or(4, |n| n.get()).min(HANDS) };
    folders(root, vec![root.to_path_buf()], Some(hands))
}

/// Watch needs to know if even one entry was missed. Ordinary looks still use whatever was readable.
pub(super) fn list(dir: &Path, dirs: &mut Vec<PathBuf>, files: &mut Contents) -> std::io::Result<bool> {
    let (out, later, other) = files;
    let mut complete = true;
    for entry in fs::read_dir(dir)? {
        let Ok(e) = entry else {
            complete = false;
            continue;
        };
        let (path, name) = (e.path(), e.file_name());
        if name.as_encoded_bytes().starts_with(b".") || name == "__MACOSX" {
            continue;
        }
        let Ok(m) = e.metadata() else {
            complete = false;
            continue;
        };
        if m.is_dir() {
            dirs.push(path);
        } else if m.is_file() && (holds_pages(&path) || about::beside(&path)) {
            out.push((path, Stamp::of(&m)));
        } else if m.is_file() && is(&path, &LATER) {
            later.push((path, Stamp::of(&m)));
        } else {
            other.push(path);
        }
    }
    Ok(complete)
}

fn folders(root: &Path, mut todo: Vec<PathBuf>, mut hands: Option<usize>) -> R<Contents> {
    let mut files = Contents::default();
    while let Some(dir) = todo.pop() {
        if let Err(e) = list(&dir, &mut todo, &mut files) {
            if dir == root || hands.is_none() {
                return Err(e.into());
            }
            continue;
        }
        // Split the stack just once, and put the answers back in the same order as walking it alone.
        // Small shelves and folders inside each piece stay on one thread.
        if let Some(count @ 2..) = hands
            && todo.len() >= 2 * HANDS
        {
            let Some(groups) = divide(root, &todo, count) else {
                // A thread or a directory couldn't be opened. Try again with just one directory open at a time.
                hands = Some(1);
                continue;
            };
            let (out, later, other) = &mut files;
            for (read, skipped, rest) in groups {
                out.extend(read);
                later.extend(skipped);
                other.extend(rest);
            }
            break;
        }
    }
    Ok(files)
}

/// A worker gets no extra hands. Pass back any failure so it can be retried after all the workers have stopped.
fn divide(root: &Path, todo: &[PathBuf], hands: usize) -> Option<Vec<Contents>> {
    thread::scope(|s| {
        let mut jobs = vec![];
        for group in todo.chunks(todo.len().div_ceil(hands)).rev() {
            jobs.push(thread::Builder::new().spawn_scoped(s, move || folders(root, group.to_vec(), None)).ok()?);
        }
        jobs.into_iter().map(|job| job.join().ok()?.ok()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_wide_folder_is_divided_once_and_every_file_keeps_its_turn() -> R<()> {
        let root = std::env::temp_dir().join(format!("ferry-wide-{}", std::process::id()));
        let mut dirs = vec![];
        for n in 0..35 {
            let dir = root.join(format!("series {n}"));
            fs::create_dir_all(dir.join("more"))?;
            for name in ["1.cbz", "more/2.png", "3.pdf", "notes", ".hidden.cbz"] {
                fs::write(dir.join(name), [])?;
            }
            dirs.push(dir);
        }
        symlink(&dirs[0], root.join("link"))?;
        let alone = walk(&root)?;
        assert_eq!((alone.0.len(), alone.1.len(), alone.2.len()), (70, 35, 36));
        assert_eq!(divide(&root, &dirs, 4).map(|groups| groups.len()), Some(4));
        assert_eq!(folders(&root, vec![root.clone()], Some(4))?, alone);
        fs::remove_dir_all(&root)?;
        assert!(together(&root).is_err());
        Ok(())
    }
}
