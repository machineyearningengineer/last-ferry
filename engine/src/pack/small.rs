//! Packing pages smaller, and getting back exactly the bytes that went in. A JPEG says the same thing in more letters than
//! it needs. Lepton, which Dropbox made for photos, says it in about a fifth fewer. Nothing is redrawn, so nothing is lost.
//!
//! A file becomes pieces, one after another: how many bytes the piece takes here, how many it was, and then the piece. If
//! those two are the same, it's stored as it was.
use super::zip;
use crate::{R, disk::Bytes};
use ferry_core::archive::{self, Source};
use lepton_jpeg::{EnabledFeatures, SingleThreadPool, decode_lepton, encode_lepton};
use std::{
    fs::File,
    io::{Cursor, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    thread,
};

/// How much to hold at once of whatever isn't a page.
pub(super) const STEP: u64 = 1 << 20;
/// How much of a file goes round all the hands at once. Eight pages of a comic fit, and enormous ones go one by one.
const ROUND: u64 = 32 << 20;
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

/// Reads along a file one byte at a time, without holding all of it.
struct Along<'a>(&'a Bytes<'a>, u64, Vec<u8>);
impl Along<'_> {
    fn at(&mut self, n: u64) -> Option<u8> {
        if n < self.1 || n - self.1 >= self.2.len() as u64 {
            (self.1, self.2) = (n, self.0.read(n, STEP.min(self.0.size().checked_sub(n)?))?);
        }
        self.2.get(usize::try_from(n - self.1).ok()?).copied()
    }
    /// If a whole JPEG starts here, where it ends. If not, where to carry on looking, so nothing is ever read twice over.
    fn page(&mut self, start: u64) -> Result<u64, u64> {
        let mut n = start + 2;
        while n - start < archive::PAGE - 1 {
            let (Some(0xff), Some(kind)) = (self.at(n), self.at(n + 1)) else { return Err(n) };
            match kind {
                0xd9 => return Ok(n + 2),
                0xff => n += 1,
                0xc0..=0xcf | 0xda..=0xfe => {
                    let (Some(a), Some(b)) = (self.at(n + 2), self.at(n + 3)) else { return Err(n) };
                    n += 2 + u64::from(u16::from_be_bytes([a, b])).max(2);
                    // The picture itself. A 0xff in it is followed by a zero, or by one of eight marks that count along.
                    while kind == 0xda && n - start < archive::PAGE - 1 {
                        match (self.at(n), self.at(n + 1)) {
                            (Some(0xff), Some(0 | 0xd0..=0xd7)) => n += 2,
                            (Some(0xff), Some(_)) => break,
                            (Some(_), Some(_)) => n += 1,
                            _ => return Err(n),
                        }
                    }
                }
                _ => return Err(n),
            }
        }
        Err(n)
    }
}

/// Where to cut a file: each JPEG by itself, and what's between them. It only looks for pages, so it's the same for a CBZ, a
/// PDF or anything else that keeps them as they are.
fn cuts(from: &Bytes) -> Vec<(u64, u64)> {
    let (mut along, mut out, mut done, mut n) = (Along(from, 0, vec![]), vec![], 0, 0);
    let until = |done: u64, n: u64, out: &mut Vec<_>| {
        out.extend((done..n).step_by(STEP as usize).map(|at| (at, STEP.min(n - at))));
    };
    while let Some(first) = along.at(n) {
        if first != 0xff || along.at(n + 1) != Some(0xd8) || along.at(n + 2) != Some(0xff) {
            n += 1;
            continue;
        }
        n = match along.page(n) {
            Ok(end) => {
                until(done, n, &mut out);
                out.push((n, end - n));
                done = end;
                end
            }
            Err(on) => on,
        };
    }
    until(done, from.size(), &mut out);
    out
}

/// Writes a file as pieces. `seen` gets the bytes as they were, in order.
pub(super) fn shrink(from: &Bytes, out: &mut dyn Write, mut seen: impl FnMut(&[u8])) -> R<()> {
    let (all, mut rest) = (cuts(from), 0);
    while let Some(next) = all.get(rest..).filter(|next| !next.is_empty()) {
        let (mut many, mut held) = (0, 0);
        while many < hands() && next.get(many).is_some_and(|(_, long)| many == 0 || held + long <= ROUND) {
            held += next.get(many).map_or(0, |(_, long)| *long);
            many += 1;
        }
        rest += many;
        let done = each(next.get(..many).unwrap_or_default(), |&(start, long)| {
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
        let (mut some, mut held) = (vec![], 0);
        while at < end && some.len() < hands() {
            let sizes = zip::read(file, at, 8).ok_or(wrong)?;
            let (now, was) = sizes.split_at(4);
            let (now, was) = (u32::from_le_bytes(now.try_into()?), u32::from_le_bytes(was.try_into()?));
            let (now, was) = (u64::from(now), u64::from(was));
            if now == 0 || now > was || was > archive::PAGE || at + 8 + now > end {
                return Err(wrong.into());
            }
            held += was;
            if held > ROUND && !some.is_empty() {
                break;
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
