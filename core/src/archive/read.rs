use super::{BOOK, END, FILES, HEAD, PAGE};
use crate::{
    Fault, Sure,
    bytes::{le16, le32, part},
};
use alloc::{string::String, vec, vec::Vec};

/// Anything with bytes in it: a file on a disk, a file on a phone, or memory.
pub trait Source {
    /// How many bytes there are.
    fn size(&self) -> u64;
    /// Exactly these bytes, or nothing if they aren't all there.
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>>;
}
impl Source for [u8] {
    fn size(&self) -> u64 {
        u64::try_from(self.len()).unwrap_or(u64::MAX)
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        part(self, start.try_into().ok()?, count.try_into().ok()?).map(<[u8]>::to_vec)
    }
}

/// One file inside a CBZ, and where its bytes are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// What the CBZ calls it.
    pub name: String,
    /// Where its bytes begin.
    pub start: u64,
    /// How many bytes it takes up in the CBZ.
    pub packed: u64,
    /// How many bytes it really has.
    pub size: u64,
    /// Whether those bytes are squeezed.
    pub squeezed: bool,
    /// The checksum the CBZ gives for it.
    pub crc: u32,
}
impl Entry {
    /// This file's bytes. It never unpacks more than the size that was promised.
    pub fn bytes(&self, from: &(impl Source + ?Sized)) -> Sure<Vec<u8>> {
        let raw = from.read(self.start, self.packed).ok_or(Fault::Damaged)?;
        if !self.squeezed {
            return Ok(raw);
        }
        // Made once at its full size. One that grows as it goes leaves every smaller one behind it in memory for a while.
        let mut out = vec![0; usize::try_from(self.size).map_err(|_| Fault::TooBig)?];
        let long = miniz_oxide::inflate::decompress_slice_iter_to_slice(&mut out, [&raw[..]].into_iter(), false, true);
        if long == Ok(out.len()) { Ok(out) } else { Err(Fault::Damaged) }
    }
    /// Whether these bytes match the checksum in the CBZ.
    pub fn intact(&self, bytes: &[u8]) -> bool {
        crc32fast::hash(bytes) == self.crc
    }
}

/// Everything inside, without reading any page.
pub fn list(from: &(impl Source + ?Sized)) -> Sure<Vec<Entry>> {
    let end = end(from)?;
    let book = from.read(end.at, end.size).ok_or(Fault::Damaged)?;
    let (mut out, mut next) = (Vec::with_capacity(end.count), 0usize);
    for _ in 0..end.count {
        let line = Line::read(&book, next).ok_or(Fault::Damaged)?;
        next = line.next;
        if line.name.ends_with(b"/") {
            continue;
        }
        line.allowed()?;
        let head = from.read(line.head, 30).ok_or(Fault::Damaged)?;
        let start = start(&head, line.head).ok_or(Fault::Damaged)?;
        // Pages come before the list of pages, so nothing can be both.
        if start.checked_add(line.packed).is_none_or(|last| last > end.at) {
            return Err(Fault::Damaged);
        }
        out.push(Entry {
            name: String::from_utf8_lossy(line.name).into_owned(),
            start,
            packed: line.packed,
            size: line.size,
            squeezed: line.how == 8,
            crc: line.crc,
        });
    }
    if overlap(out.iter().map(|e| (e.start, e.packed)).collect()) { Err(Fault::Overlap) } else { Ok(out) }
}

/// The last thing in a ZIP. It says where the list of files is.
struct End {
    count: usize,
    size: u64,
    at: u64,
}
/// Nearly every CBZ ends with these 22 bytes. A comment can add up to 65,535 bytes and contain the same signature.
fn end(from: &(impl Source + ?Sized)) -> Sure<End> {
    let all = from.size();
    for look in [22.min(all), 65_557.min(all)] {
        let tail = from.read(all.saturating_sub(look), look).ok_or(Fault::Damaged)?;
        let ends = tail.windows(4).enumerate().rev().filter(|(_, word)| *word == END);
        if let Some(found) = ends.filter_map(|(at, _)| tail.get(at..)).find_map(parse_end) {
            return found;
        }
    }
    Err(Fault::NotAnArchive)
}
const LIST: u64 = 16 << 20; // the most bytes the list of files may take up. Six thousand long names take about 2 MiB
fn parse_end(b: &[u8]) -> Option<Sure<End>> {
    if b.get(22..)?.len() != usize::from(le16(b, 20)?) {
        return None;
    }
    let (count, size, at) = (le16(b, 10)?, le32(b, 12)?, le32(b, 16)?);
    Some(if at == u32::MAX || count == u16::MAX {
        Err(Fault::TooLong)
    } else if usize::from(count) > FILES || u64::from(size) > LIST {
        Err(Fault::TooMany)
    } else {
        Ok(End { count: count.into(), size: size.into(), at: at.into() })
    })
}

/// One line of the list of files.
struct Line<'a> {
    flags: u16,
    how: u16,
    crc: u32,
    packed: u64,
    size: u64,
    head: u64,
    name: &'a [u8],
    next: usize,
}
impl<'a> Line<'a> {
    fn read(book: &'a [u8], at: usize) -> Option<Line<'a>> {
        let b = book.get(at..).filter(|b| b.starts_with(&BOOK))?;
        let (name, extra, note) = (le16(b, 28)?, le16(b, 30)?, le16(b, 32)?);
        let long = 46usize.checked_add(name.into())?.checked_add(extra.into())?.checked_add(note.into())?;
        Some(Line {
            flags: le16(b, 8)?,
            how: le16(b, 10)?,
            crc: le32(b, 16)?,
            packed: le32(b, 20)?.into(),
            size: le32(b, 24)?.into(),
            head: le32(b, 42)?.into(),
            name: part(b, 46, name.into())?,
            next: at.checked_add(long)?,
        })
    }
    fn allowed(&self) -> Sure<()> {
        if self.flags & 1 != 0 {
            Err(Fault::Locked)
        } else if !matches!(self.how, 0 | 8) {
            Err(Fault::Unreadable)
        } else if self.packed > PAGE || self.size > PAGE {
            Err(Fault::TooBig)
        } else if self.how == 0 && self.packed != self.size {
            Err(Fault::Damaged)
        } else {
            Ok(())
        }
    }
}
/// Where a file's bytes begin, which only the short note in front of it knows.
fn start(head: &[u8], at: u64) -> Option<u64> {
    let (name, extra) = (le16(head, 26)?, le16(head, 28)?);
    let long = 30u64.checked_add(name.into())?.checked_add(extra.into())?;
    at.checked_add(long).filter(|_| head.starts_with(&HEAD))
}
/// Two files sharing the same bytes is how a tiny CBZ pretends to be enormous.
fn overlap(mut spans: Vec<(u64, u64)>) -> bool {
    spans.sort_unstable();
    spans.array_windows().any(|[(start, long), (next, _)]| start.saturating_add(*long) > *next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_exact() {
        assert!(!overlap([(5, 5), (0, 5)].to_vec()) && overlap([(4, 5), (0, 5)].to_vec()));
        let line = |how, packed, size| Line { flags: 0, how, crc: 0, packed, size, head: 0, name: b"", next: 0 };
        assert_eq!(line(8, PAGE, PAGE).allowed(), Ok(()));
        for (packed, size) in [(PAGE + 1, 1), (1, PAGE + 1)] {
            assert_eq!(line(8, packed, size).allowed(), Err(Fault::TooBig));
        }
        let end = |count: u16| {
            let mut b = [0; 22];
            b[10..12].copy_from_slice(&count.to_le_bytes());
            parse_end(&b).map(|end| end.map(|end| end.count))
        };
        assert_eq!((end(6000), end(6001)), (Some(Ok(FILES)), Some(Err(Fault::TooMany))));
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Any 22 bytes at the end of a file: too many files is refused, and nothing crashes.
    #[kani::proof]
    fn the_end_is_read_safely() {
        let b: [u8; 22] = kani::any();
        if let Some(Ok(end)) = parse_end(&b) {
            assert!(end.count <= FILES && end.at < u64::from(u32::MAX));
        }
    }
    /// Any line at any place: its name is inside the list, the next line is further on, and no page passes the limit.
    #[kani::proof]
    #[kani::unwind(5)]
    fn a_line_is_read_safely() {
        let b: [u8; 64] = kani::any();
        let at: usize = kani::any();
        if let Some(line) = Line::read(&b, at) {
            assert!(line.next >= at + 46 && line.name.len() <= 18);
            if line.allowed().is_ok() {
                assert!(line.packed <= PAGE && line.size <= PAGE && (line.how == 8 || line.packed == line.size));
            }
        }
    }
    /// If two spans contain the same byte, overlap detects it.
    #[kani::proof]
    #[kani::unwind(5)]
    fn sharing_bytes_is_noticed() {
        let spans: [(u32, u32); 2] = kani::any();
        let wide = spans.map(|(a, n)| (u64::from(a), u64::from(n)));
        let shared: u64 = kani::any();
        let inside = |(start, long): (u64, u64)| shared >= start && shared < start + long;
        if inside(wide[0]) && inside(wide[1]) {
            assert!(overlap(wide.to_vec()));
        }
    }
}
