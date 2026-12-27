//! Tells a drive that's away from a folder that was emptied, and a disk that won't answer from a damaged comic.
use super::{Look, comic};
use crate::{
    R, alone,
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
fn bare(entries: fs::ReadDir) -> io::Result<bool> {
    let ours =
        |name: &[u8]| !name.starts_with(b".") || (name.starts_with(PART.as_bytes()) && name != alone::PLACE.as_bytes());
    for e in entries {
        if ours(e?.file_name().as_encoded_bytes()) {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Only if the folder is really there. One on a drive that isn't plugged in is missing, or looks empty. Ask before
/// anything is taken for removed.
pub(crate) fn plugged(shelf: &Shelf) -> R<()> {
    match offline(shelf)? {
        Some(why) => Err(why.into()),
        None => Ok(()),
    }
}
/// Only a missing, inaccessible or empty root can stand in for an unplugged drive. Once open,
/// errors reading entries or the index must reach the caller.
pub(crate) fn offline(shelf: &Shelf) -> R<Option<String>> {
    let root = shelf.root.display();
    let entries = match fs::read_dir(&shelf.root) {
        Ok(entries) => entries,
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied) => {
            return Ok(Some(format!(
                "I can't read {root}: {e}. If it's on a drive or a network share, connect that first. Your shelf stays as it was. If you deleted it yourself, make an empty folder there and run `ferry look --again`"
            )));
        }
        Err(e) => return Err(e.into()),
    };
    if bare(entries)? && !shelf.stamps()?.is_empty() {
        return Ok(Some(format!(
            "{root} is empty, as if its drive isn't plugged in, so your shelf stays as it was. If you emptied it yourself, run `ferry look --again`"
        )));
    }
    Ok(None)
}
/// A drive can go away while waiting for another look. An empty mount can't finish an interrupted
/// look or replace a known shelf at startup. Only an explicit look with --again can confirm it.
pub(super) fn left(shelf: &Shelf, expected: bool, look: Look) -> R<()> {
    let empty = fs::read_dir(&shelf.root).and_then(bare)?;
    if empty && (expected || (look != Look::Again && shelf.own("scanning")?.is_some())) {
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
