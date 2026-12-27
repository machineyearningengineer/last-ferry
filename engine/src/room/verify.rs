//! Only the finished work's own files qualify. The cache, another edition and temporary pages do not.
use super::{Bytes, File, Path, Print, R, Release, Shelf, Work, changing, counts, leaving, list, scan};
use ferry_core::archive::Entry;

pub(crate) fn verified(shelf: &Shelf, home: &Path, release: &Print) -> R<bool> {
    if leaving(shelf, home, release)? || !counts(shelf, home, release, true)? {
        return Ok(false);
    }
    scan::plugged(shelf)?;
    let Some(work) = shelf.work_of(release)?.filter(Work::here) else { return Ok(false) };
    let Some(raw) = shelf.release(release)? else { return Ok(false) };
    let manifest: Release = list::open_claimed(&raw)?;
    let files = shelf.files_of(work.id)?;
    let mut expected = manifest.files.iter();
    for path in &files {
        let file = File::open(path)?;
        crate::disk::past_the_cache(&file);
        let from = Bytes(&file, file.metadata()?.len());
        for page in shelf.pages(path)? {
            let Some(want) = expected.next() else { return Ok(false) };
            if page.print != want.print || page.bytes != want.bytes {
                return Ok(false);
            }
            let entry = Entry {
                name: page.name,
                start: page.start,
                packed: page.packed,
                size: page.bytes,
                squeezed: page.squeezed,
                crc: 0,
            };
            if Print::of(&entry.bytes(&from)?) != want.print {
                return Ok(false);
            }
        }
        if changing(shelf, path)? {
            return Ok(false);
        }
    }
    // Check again after the disk reads, especially if this device also started making room.
    Ok(!manifest.files.is_empty()
        && expected.next().is_none()
        && shelf.files_of(work.id)? == files
        && counts(shelf, home, release, true)?
        && !leaving(shelf, home, release)?)
}
