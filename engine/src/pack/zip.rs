//! An ordinary ZIP as big as a disk, so any unzip tool can open a pack. Nothing in it is squeezed by the ZIP itself.
//!
//! The core reads other people's CBZs, and stops at sizes no comic needs. This only reads what `ferry pack` wrote.
use crate::R;
use std::{
    fs::File,
    io::{self, Write},
    os::unix::fs::FileExt,
};

/// The first thing in the file, so anybody can tell what it is without opening it. EPUB does the same.
const KIND: (&str, &[u8]) = ("mimetype", b"application/vnd.ferry+zip");
/// Local header and directory record, with the largest ZIP64 extras.
pub(super) fn record(name: usize) -> u64 {
    30 + 20 + 46 + 28 + 2 * name as u64
}
/// The marker, the manifest headers and all three possible end records.
pub(super) fn overhead(manifest: usize) -> u64 {
    record(KIND.0.len()) + KIND.1.len() as u64 + record(manifest) + 56 + 20 + 22
}
const HEAD: &[u8] = b"PK\x03\x04";
const BOOK: &[u8] = b"PK\x01\x02";
const END: &[u8] = b"PK\x05\x06";
const FAR_END: &[u8] = b"PK\x06\x06";
const POINTER: &[u8] = b"PK\x06\x07";
/// A plain file that you can read and change, and others can read. Without it, some unzip tools make files nobody can open,
/// and the one on a Mac can't make names that aren't in English.
const MODE: [u8; 4] = (0o100_644_u32 << 16).to_le_bytes();
/// From here on, a size needs the wide kind of ZIP. It leaves room for a file that grows a little when it's packed.
const WIDE: u64 = 4_000_000_000;
const FULL: u64 = u32::MAX as u64;
/// The longest list of files we'll read into memory. It's about a million of them.
pub(super) const MOST: u64 = 256 << 20;

fn low(n: u64) -> [u8; 4] {
    u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes()
}

/// Writes one entry's bytes, and adds up its checksum on the way.
pub(super) struct Pen<'a> {
    file: &'a File,
    at: u64,
    sum: crc32fast::Hasher,
}
#[cfg(test)]
impl Pen<'_> {
    /// Leaves a hole, which a disk doesn't store.
    pub(super) fn leave(&mut self, long: u64) {
        self.at += long;
    }
}
impl Write for Pen<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.file.write_all_at(b, self.at)?;
        self.at += b.len() as u64;
        self.sum.update(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) struct Zip<'a> {
    file: &'a File,
    at: u64,
    count: u64,
    book: Vec<u8>,
}
impl<'a> Zip<'a> {
    pub(super) fn new(file: &'a File) -> R<Zip<'a>> {
        let mut zip = Zip { file, at: 0, count: 0, book: vec![] };
        zip.put(KIND.0, KIND.1.len() as u64, |pen| Ok(pen.write_all(KIND.1)?))?;
        Ok(zip)
    }
    /// Adds a file of about this size. If `fill` fails, it's as if this was never called, and the next one goes here.
    pub(super) fn put(&mut self, name: &str, about: u64, fill: impl FnOnce(&mut Pen) -> R<()>) -> R<()> {
        let (wide, long) = (about >= WIDE, u16::try_from(name.len())?);
        let start = self.at + 30 + u64::from(long) + if wide { 20 } else { 0 };
        let mut pen = Pen { file: self.file, at: start, sum: crc32fast::Hasher::new() };
        fill(&mut pen)?;
        let size = pen.at - start;
        if !wide && size >= FULL {
            return Err("it grew while it was being packed".into());
        }
        // Version, whether the name needs more than plain letters, not squeezed, no time, and the first date a ZIP can hold.
        let needs = if wide || self.at >= FULL { 45 } else { 20 };
        let mut facts = vec![needs, 0, 0, if name.is_ascii() { 0 } else { 8 }, 0, 0, 0, 0, 0x21, 0];
        facts.extend(pen.sum.finalize().to_le_bytes());
        let shown = low(if wide { FULL } else { size });
        facts.extend([shown, shown].concat());
        facts.extend(long.to_le_bytes());

        let sizes = if wide { [size.to_le_bytes(), size.to_le_bytes()].concat() } else { vec![] };
        let extra = |more: &[u8]| -> Vec<u8> {
            let all = [&sizes, more].concat();
            if all.is_empty() { all } else { [&[1, 0, all.len() as u8, 0], &all[..]].concat() }
        };
        let near = extra(&[]);
        let head = [HEAD, &facts, &[near.len() as u8, 0], name.as_bytes(), &near].concat();
        self.file.write_all_at(&head, self.at)?;

        let far = if self.at >= FULL { extra(&self.at.to_le_bytes()) } else { near };
        for piece in
            [BOOK, &[45, 3], &facts, &[far.len() as u8, 0], &[0; 6], &MODE, &low(self.at), name.as_bytes(), &far]
        {
            self.book.extend(piece);
        }
        (self.at, self.count) = (pen.at, self.count + 1);
        Ok(())
    }
    /// Writes the list of files, and cuts off anything left behind it. Says how long the whole thing is.
    pub(super) fn finish(self) -> R<u64> {
        let (at, size, count) = (self.at, self.book.len() as u64, self.count);
        if size > MOST {
            return Err("There are too many files for one pack. Pack a folder inside it".into());
        }
        let mut out = self.book;
        if at >= FULL || size >= FULL || count >= 0xffff {
            for piece in [FAR_END, &44u64.to_le_bytes(), &[45, 3, 45, 0], &[0; 8]] {
                out.extend(piece);
            }
            for n in [count, count, size, at] {
                out.extend(n.to_le_bytes());
            }
            out.extend([POINTER, &[0; 4], &(at + size).to_le_bytes(), &[1, 0, 0, 0]].concat());
        }
        let few = u16::try_from(count).unwrap_or(u16::MAX).to_le_bytes();
        out.extend([END, &[0; 4], &few, &few, &low(size), &low(at), &[0; 2]].concat());
        self.file.write_all_at(&out, at)?;
        let long = at + out.len() as u64;
        self.file.set_len(long)?;
        Ok(long)
    }
}

/// One file inside, and where its bytes are.
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) start: u64,
    pub(super) size: u64,
}

pub(super) fn read(file: &File, start: u64, count: u64) -> Option<Vec<u8>> {
    let mut b = vec![0; usize::try_from(count).ok()?];
    file.read_exact_at(&mut b, start).ok()?;
    Some(b)
}
fn n16(b: &[u8], at: usize) -> Option<u64> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?).into())
}
fn n32(b: &[u8], at: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?).into())
}
fn n64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// Whether this says it's a pack.
pub(super) fn is_pack(file: &File) -> bool {
    let kind = [KIND.0.as_bytes(), KIND.1].concat();
    read(file, 0, 30 + kind.len() as u64).is_some_and(|b| b.starts_with(HEAD) && b.ends_with(&kind))
}
/// Everything inside, or nothing if any of it doesn't add up. Each one is inside the file, whatever the list says.
pub(super) fn list(file: &File) -> Option<Vec<Entry>> {
    let all = file.metadata().ok()?.len();
    let end = read(file, all.checked_sub(22)?, 22).filter(|b| b.starts_with(END))?;
    let (mut count, mut size, mut at) = (n16(&end, 10)?, n32(&end, 12)?, n32(&end, 16)?);
    if count == 0xffff || size == FULL || at == FULL {
        let pointer = read(file, all.checked_sub(42)?, 20).filter(|b| b.starts_with(POINTER))?;
        let far = read(file, n64(&pointer, 8)?, 56).filter(|b| b.starts_with(FAR_END))?;
        (count, size, at) = (n64(&far, 32)?, n64(&far, 40)?, n64(&far, 48)?);
    }
    if size > MOST || at.checked_add(size)? > all {
        return None;
    }
    let (book, mut next, mut out) = (read(file, at, size)?, 0usize, vec![]);
    for _ in 0..count {
        let b = book.get(next..).filter(|b| b.starts_with(BOOK))?;
        let (name, extra) = (n16(b, 28)? as usize, n16(b, 30)? as usize);
        let (locked, how, packed, mut long, mut head) =
            (n16(b, 8)? & 1, n16(b, 10)?, n32(b, 20)?, n32(b, 24)?, n32(b, 42)?);
        let more = b.get(46 + name..46 + name + extra)?;
        // The wide numbers are in this order, and only the ones that didn't fit.
        let mut wide = 4;
        if long == FULL {
            long = n64(more, wide)?;
            wide += 16;
        }
        if head == FULL {
            head = n64(more, wide)?;
        }
        if locked != 0 || how != 0 || (packed != FULL && packed != long) {
            return None;
        }
        let near = read(file, head, 30).filter(|b| b.starts_with(HEAD))?;
        let start = head.checked_add(30 + n16(&near, 26)? + n16(&near, 28)?)?;
        if start.checked_add(long)? > at {
            return None;
        }
        out.push(Entry { name: std::str::from_utf8(b.get(46..46 + name)?).ok()?.into(), start, size: long });
        next += 46 + name + extra;
    }
    Some(out)
}
