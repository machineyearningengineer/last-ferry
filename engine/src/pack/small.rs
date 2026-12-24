//! Packing pages smaller, and getting back exactly the bytes that went in. A JPEG says the same thing in more letters than
//! it needs. Lepton, which Dropbox made for photos, says it in about a fifth fewer. Nothing is redrawn, so nothing is lost.
//!
//! A file becomes pieces, one after another: how many bytes the piece takes here, how many it was, and then the piece. If
//! those two are the same, it's stored as it was.
use super::zip;
use crate::{R, disk::Bytes, scan};
use ferry_core::archive::{self, Source};
use lepton_jpeg::{EnabledFeatures, SingleThreadPool, decode_lepton, encode_lepton};
use std::{
    fs::File,
    io::{Cursor, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    thread,
};

/// How much to hold at once of whatever isn't a page.
pub(super) const STEP: u64 = 1 << 20;
/// Bigger pictures than this are stored as they were, so a page can't ask for all the memory.
const MEMORY: u64 = 128 << 20;

fn limits(mut f: EnabledFeatures) -> EnabledFeatures {
    f.max_jpeg_coefficient_bytes = MEMORY;
    f.max_jpeg_file_size = archive::PAGE as u32;
    f
}
pub(super) fn hands() -> usize {
    thread::available_parallelism().map_or(4, |n| n.get()).min(8)
}
/// Each on its own thread, and back in the same order.
fn each<A: Sync, B: Send>(all: &[A], work: impl Fn(&A) -> R<B> + Sync) -> R<Vec<B>> {
    let safe = |a: &A| catch_unwind(AssertUnwindSafe(|| work(a))).unwrap_or_else(|_| Err("a page confused it".into()));
    thread::scope(|s| {
        let all: Vec<_> = all.iter().map(|a| s.spawn(|| safe(a))).collect();
        all.into_iter().map(|one| one.join().unwrap_or_else(|_| Err("a page confused it".into()))).collect()
    })
}

fn smaller(page: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    let f = limits(EnabledFeatures::compat_lepton_vector_write());
    encode_lepton(&mut Cursor::new(page), &mut Cursor::new(&mut out), &f, &SingleThreadPool::default()).ok()?;
    // Only worth it if it's smaller, and only true if it comes back the same.
    (out.len() < page.len() && bigger(&out, page.len()).is_some_and(|back| back == page)).then_some(out)
}
fn bigger(small: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; size];
    // Writing past the end of this fails, so it never makes more than was promised.
    let (mut room, f) = (&mut out[..], limits(EnabledFeatures::compat_lepton_vector_read()));
    decode_lepton(&mut Cursor::new(small), &mut room, &f, &SingleThreadPool::default()).ok()?;
    room.is_empty().then_some(out)
}

/// Where to cut a file: each page by itself, and what's between them.
fn cuts(at: &Path, from: &Bytes) -> Vec<(u64, u64)> {
    let mut pages: Vec<(u64, u64)> = if scan::archive(at) {
        let inside = archive::list(from).unwrap_or_default();
        inside.iter().filter(|e| !e.squeezed && e.packed > 0).map(|e| (e.start, e.packed)).collect()
    } else {
        vec![(0, from.size())].into_iter().filter(|(_, long)| (1..=archive::PAGE).contains(long)).collect()
    };
    pages.sort_unstable();
    let (mut out, mut done) = (vec![], 0);
    for (start, long) in pages.into_iter().chain([(from.size(), 0)]) {
        while done < start {
            let step = STEP.min(start - done);
            out.push((done, step));
            done += step;
        }
        if long > 0 {
            out.push((start, long));
            done = start + long;
        }
    }
    out
}

/// Writes a file as pieces. `seen` gets the bytes as they were, in order.
pub(super) fn shrink(at: &Path, from: &Bytes, out: &mut dyn Write, mut seen: impl FnMut(&[u8])) -> R<()> {
    for some in cuts(at, from).chunks(hands()) {
        let done = each(some, |&(start, long)| {
            let was = from.read(start, long).ok_or("it's being changed")?;
            let small = if was.starts_with(&[0xff, 0xd8]) { smaller(&was) } else { None };
            Ok((was, small))
        })?;
        for (was, small) in done {
            let now = small.as_ref().unwrap_or(&was);
            for n in [now.len(), was.len()] {
                out.write_all(&u32::try_from(n)?.to_le_bytes())?;
            }
            out.write_all(now)?;
            seen(&was);
        }
    }
    Ok(())
}

/// Turns pieces back into the file they were.
pub(super) fn grow(file: &File, start: u64, size: u64, out: &mut dyn FnMut(&[u8]) -> R<()>) -> R<()> {
    let (mut at, end, wrong) = (start, start + size, "it's damaged inside the pack");
    while at < end {
        let mut some = vec![];
        while at < end && some.len() < hands() {
            let sizes = zip::read(file, at, 8).ok_or(wrong)?;
            let (now, was) = sizes.split_at(4);
            let (now, was) = (u32::from_le_bytes(now.try_into()?), u32::from_le_bytes(was.try_into()?));
            let (now, was) = (u64::from(now), u64::from(was));
            if now == 0 || now > was || was > archive::PAGE || at + 8 + now > end {
                return Err(wrong.into());
            }
            some.push((at + 8, now, was));
            at += 8 + now;
        }
        let done = each(&some, |&(from, now, was)| {
            let raw = zip::read(file, from, now).ok_or(wrong)?;
            Ok(if now == was { raw } else { bigger(&raw, usize::try_from(was)?).ok_or(wrong)? })
        })?;
        done.iter().try_for_each(|piece| out(piece))?;
    }
    Ok(())
}
