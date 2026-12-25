//! Tells a drive that's away from a folder that was emptied, and a disk that won't answer from a damaged comic.
use super::{Changes, comic, walk};
use crate::{
    R, alone, coming,
    copy::PART,
    disk::{self, Bytes},
    shelf::{Opened, Shelf},
};
use ferry_core::archive;
use std::{
    cell::Cell,
    fs::{self, File},
    io,
    os::unix::fs::FileExt,
    path::Path,
};

/// Whether nothing's in it but what a computer hides there by itself. What Ferry hides counts, because that's only on
/// the real drive. The numbers of your devices don't, because they may have been left where a drive should be.
fn bare(root: &Path) -> io::Result<bool> {
    let ours =
        |name: &[u8]| !name.starts_with(b".") || (name.starts_with(PART.as_bytes()) && name != alone::PLACE.as_bytes());
    for e in fs::read_dir(root)? {
        if ours(e?.file_name().as_encoded_bytes()) {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Only if the folder is really there. One on a drive that isn't plugged in is missing, or looks empty. Ask before
/// anything is taken for removed.
pub(crate) fn plugged(shelf: &Shelf) -> R<()> {
    let root = shelf.root.display();
    let empty = bare(&shelf.root).map_err(|e| {
        format!("I can't read {root}: {e}. If it's on a drive or a network share, connect that first. Your shelf stays as it was. If you deleted it yourself, make an empty folder there and run `ferry look --again`")
    })?;
    if empty && !shelf.stamps()?.is_empty() {
        return Err(format!("{root} is empty, as if its drive isn't plugged in, so your shelf stays as it was. If you emptied it yourself, run `ferry look --again`").into());
    }
    Ok(())
}
/// What changed since the last scan, without reading any of it. Lists of what's coming look after themselves.
pub(crate) fn changes(shelf: &Shelf) -> R<Changes> {
    plugged(shelf)?;
    let mut known = shelf.stamps()?;
    known.retain(|path, _| !coming::is_list(path));
    let (files, ..) = walk(&shelf.root)?;
    // A drive that isn't plugged in can look like an empty folder. Nobody takes out everything at once by accident.
    if files.is_empty() && !known.is_empty() {
        return Err("The folder is empty now, so what you share stays as it was".into());
    }
    let mut out: Changes =
        files.into_iter().filter(|(at, now)| known.remove(at) != Some(*now)).map(|(at, now)| (at, Some(now))).collect();
    out.extend(known.into_keys().map(|at| (at, None)));
    Ok(out)
}
/// Only if it's still there after a look that found `some` files. A folder that was empty from the start is the caller's
/// to judge.
pub(super) fn left(shelf: &Shelf, some: bool) -> R<()> {
    if bare(&shelf.root).map_or(true, |empty| empty && some) {
        plugged(shelf)?;
        return Err("The folder went away for a moment, so your shelf stays as it was".into());
    }
    Ok(())
}

/// Remembers whether the disk couldn't give what's in the file. That says nothing about the comic.
pub(super) struct Tried<'a>(Bytes<'a>, Cell<bool>);
impl archive::Source for Tried<'_> {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        let got = self.0.read(start, count);
        if got.is_none() && start.checked_add(count).is_some_and(|end| end <= self.size()) {
            self.1.set(true);
        }
        got
    }
}
/// What `read` makes of a file, and whether the disk gave all of it.
pub(super) fn tried(f: &File, len: u64, read: impl Fn(&Tried) -> R<Opened>) -> R<Opened> {
    let from = Tried(Bytes(f, len), Cell::default());
    let got = read(&from);
    if !from.1.get() {
        return got;
    }
    let o = got.unwrap_or_else(|e| Opened { trouble: vec![e.to_string()], ..Opened::default() });
    Ok(Opened { unread: true, ..o })
}
/// What's in an archive, whatever it's called. Only if the disk gave all of it.
pub(crate) fn unpack(f: &File, len: u64) -> R<Opened> {
    let o = tried(f, len, comic)?;
    if o.unread { Err("it can't be read".into()) } else { Ok(o) }
}
/// Whether the disk still gives anything from this file. If not, its drive has gone, and one bad spot hasn't.
pub(crate) fn reads(path: &Path) -> bool {
    File::open(path).is_ok_and(|f| {
        disk::past_the_cache(&f);
        f.read_at(&mut [0], 0).is_ok()
    })
}
