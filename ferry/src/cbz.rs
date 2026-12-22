//! Reads the pages of a CBZ where they sit, without unpacking it. Every byte in the file is treated as hostile.
use crate::{R, no};
use std::{fs::File, io::Write, os::unix::fs::FileExt};

const FILES: usize = 6000;
pub const PAGE: u64 = 64 << 20;
const PIXELS: u64 = 100_000_000;
pub const SEAL: &str = "ferry/release.json";

/// One file inside a CBZ, and where its bytes are.
pub struct Entry {
    pub name: String,
    pub start: u64,
    pub packed: u64,
    pub size: u64,
    pub squeezed: bool,
    pub crc: u32,
}

fn part(b: &[u8], at: usize, n: usize) -> R<&[u8]> {
    at.checked_add(n).and_then(|end| b.get(at..end)).ok_or_else(|| no("damaged file"))
}
fn two(b: &[u8], at: usize) -> R<usize> {
    Ok(u16::from_le_bytes(part(b, at, 2)?.try_into()?) as usize)
}
fn four(b: &[u8], at: usize) -> R<u64> {
    Ok(u32::from_le_bytes(part(b, at, 4)?.try_into()?) as u64)
}
pub fn read_at(f: &File, start: u64, n: u64) -> R<Vec<u8>> {
    let mut b = vec![0; usize::try_from(n)?];
    f.read_exact_at(&mut b, start).map_err(|_| no("damaged file"))?;
    Ok(b)
}

/// Everything inside, without reading any page.
pub fn list(f: &File, len: u64) -> R<Vec<Entry>> {
    let from = len.saturating_sub(65_557);
    let tail = read_at(f, from, len - from)?;
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| no("not a CBZ"))?;
    let (count, size, at) = (two(&tail, end + 10)?, four(&tail, end + 12)?, four(&tail, end + 16)?);
    if at == u32::MAX as u64 || count == 0xffff {
        return Err(no("over 4 GB, which this version can't read"));
    }
    if count > FILES {
        return Err(no("too many files inside"));
    }
    if at + size > len {
        return Err(no("damaged file"));
    }
    let book = read_at(f, at, size)?;
    let (mut out, mut used, mut o) = (Vec::with_capacity(count), Vec::with_capacity(count), 0);
    for _ in 0..count {
        if part(&book, o, 4)? != b"PK\x01\x02" {
            return Err(no("damaged file"));
        }
        let (flags, how, crc, packed, size) = (
            two(&book, o + 8)?,
            two(&book, o + 10)?,
            four(&book, o + 16)? as u32,
            four(&book, o + 20)?,
            four(&book, o + 24)?,
        );
        let (name, extra, note, head) =
            (two(&book, o + 28)?, two(&book, o + 30)?, two(&book, o + 32)?, four(&book, o + 42)?);
        let name_bytes = part(&book, o + 46, name)?;
        o += 46 + name + extra + note;
        if name_bytes.ends_with(b"/") {
            continue;
        }
        if flags & 1 != 0 {
            return Err(no("locked with a password"));
        }
        if how != 0 && how != 8 {
            return Err(no("packed in a way this version can't read"));
        }
        if packed > PAGE || size > PAGE || (how == 0 && packed != size) {
            return Err(no("a file inside is too big"));
        }
        let first = read_at(f, head, 30)?;
        if &first[..4] != b"PK\x03\x04" {
            return Err(no("damaged file"));
        }
        let start = head + 30 + two(&first, 26)? as u64 + two(&first, 28)? as u64;
        if start + packed > len {
            return Err(no("damaged file"));
        }
        used.push((head, start + packed));
        out.push(Entry {
            name: String::from_utf8_lossy(name_bytes).into_owned(),
            start,
            packed,
            size,
            squeezed: how == 8,
            crc,
        });
    }
    // Two entries sharing the same bytes is how a tiny file pretends to be enormous.
    used.sort_unstable();
    if used.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(no("files inside overlap"));
    }
    Ok(out)
}

/// One file's bytes. It never unpacks more than the size the CBZ promised.
pub fn bytes(f: &File, start: u64, packed: u64, size: u64, squeezed: bool) -> R<Vec<u8>> {
    let raw = read_at(f, start, packed)?;
    if !squeezed {
        return Ok(raw);
    }
    let out =
        miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, size as usize).map_err(|_| no("damaged file"))?;
    if out.len() as u64 == size { Ok(out) } else { Err(no("damaged file")) }
}

/// What a file is comes from its bytes, never its name. Anything not on this list isn't a page.
pub fn kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if b.get(4..12) == Some(b"ftypavif") || b.get(4..12) == Some(b"ftypavis") {
        Some("image/avif")
    } else {
        None
    }
}

/// A few bytes can claim to be a picture big enough to use all of a phone's memory.
pub fn too_big_to_show(kind: &str, b: &[u8]) -> bool {
    let be = |at: usize, n: usize| b.get(at..at + n).map(|x| x.iter().fold(0u64, |a, v| a << 8 | *v as u64));
    let size = match kind {
        "image/png" => be(16, 4).zip(be(20, 4)),
        "image/jpeg" => {
            let mut o = 2;
            loop {
                match (b.get(o), b.get(o + 1)) {
                    (Some(0xff), Some(0xff)) => o += 1,
                    (Some(0xff), Some(m)) if (0xc0..=0xcf).contains(m) && ![0xc4, 0xc8, 0xcc].contains(m) => {
                        break be(o + 5, 2).zip(be(o + 7, 2));
                    }
                    (Some(0xff), Some(_)) => match be(o + 2, 2) {
                        Some(n) if n >= 2 => o += 2 + n as usize,
                        _ => break None,
                    },
                    _ => break None,
                }
            }
        }
        _ => None,
    };
    size.is_some_and(|(w, h)| w.saturating_mul(h) > PIXELS)
}

/// "Page 2" comes before "page 10".
pub fn in_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn bits(s: &str) -> Vec<(bool, String, usize)> {
        let mut out: Vec<(bool, String, usize)> = vec![];
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some(x) if x.0 == d => x.1.push(c),
                _ => out.push((d, c.to_string(), 0)),
            }
        }
        for x in &mut out {
            if x.0 {
                x.1 = x.1.trim_start_matches('0').to_string();
                x.2 = x.1.len()
            } else {
                x.1 = x.1.to_lowercase()
            }
        }
        out
    }
    bits(a).iter().map(|x| (!x.0, x.2, &x.1)).cmp(bits(b).iter().map(|x| (!x.0, x.2, &x.1))).then_with(|| a.cmp(b))
}

/// Writes an ordinary CBZ. Pictures are already small, so nothing is squeezed twice.
pub struct Writer<W: Write> {
    out: W,
    at: u64,
    book: Vec<(String, Vec<u8>)>,
}
impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Writer { out, at: 0, book: vec![] }
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> R<()> {
        let (size, head) = (
            u32::try_from(data.len())?,
            u32::try_from(self.at).map_err(|_| no("over 4 GB, which this version can't write"))?,
        );
        let mut h = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]; // version, flags, not squeezed, no time, the first date a ZIP can hold
        for n in [crc32fast::hash(data), size, size] {
            h.extend(n.to_le_bytes())
        }
        h.extend((name.len() as u16).to_le_bytes());
        h.extend([0, 0]);
        self.out.write_all(b"PK\x03\x04")?;
        self.out.write_all(&h)?;
        self.out.write_all(name.as_bytes())?;
        self.out.write_all(data)?;
        let mut c = b"PK\x01\x02\x14\0".to_vec();
        c.extend(&h);
        c.extend([0; 10]);
        c.extend(head.to_le_bytes());
        c.extend(name.as_bytes());
        self.at += (30 + name.len() + data.len()) as u64;
        self.book.push((name.to_string(), c));
        Ok(())
    }
    /// Pages are written as they arrive, but listed in reading order.
    pub fn finish(mut self) -> R<W> {
        self.book.sort_by(|a, b| in_order(&a.0, &b.0));
        let n = u16::try_from(self.book.len())?.to_le_bytes();
        let size: usize = self.book.iter().map(|x| x.1.len()).sum();
        let at = u32::try_from(self.at).map_err(|_| no("over 4 GB, which this version can't write"))?;
        for (_, c) in &self.book {
            self.out.write_all(c)?
        }
        self.out.write_all(b"PK\x05\x06\0\0\0\0")?;
        self.out.write_all(&n)?;
        self.out.write_all(&n)?;
        self.out.write_all(&(size as u32).to_le_bytes())?;
        self.out.write_all(&at.to_le_bytes())?;
        self.out.write_all(&[0, 0])?;
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same "random" numbers every time, so a failure can be repeated.
    pub fn dice(mut s: u64) -> impl FnMut(usize) -> usize {
        move |n| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s % n.max(1) as u64) as usize
        }
    }
    fn on_disk(b: &[u8]) -> File {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "ferry-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::write(&p, b).unwrap();
        let f = File::options().read(true).write(true).open(&p).unwrap();
        std::fs::remove_file(p).unwrap();
        f
    }
    fn make(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut w = Writer::new(vec![]);
        for (n, d) in files {
            w.add(n, d).unwrap()
        }
        w.finish().unwrap()
    }
    fn read(b: &[u8]) -> R<Vec<(String, Vec<u8>)>> {
        let f = on_disk(b);
        list(&f, b.len() as u64)?
            .iter()
            .map(|e| Ok((e.name.clone(), bytes(&f, e.start, e.packed, e.size, e.squeezed)?)))
            .collect()
    }
    #[test]
    fn whatever_goes_in_comes_out() {
        let mut r = dice(7);
        for _ in 0..200 {
            let files: Vec<_> =
                (0..r(30)).map(|i| (format!("{i:04}.png"), (0..r(3000)).map(|_| r(256) as u8).collect())).collect();
            assert_eq!(read(&make(&files)).unwrap(), files)
        }
    }
    #[test]
    fn damaged_files_never_crash_it() {
        let mut r = dice(99);
        let good = make(&(0..4).map(|i| (format!("{i}.png"), vec![i; 300])).collect::<Vec<_>>());
        let f = on_disk(&good);
        for _ in 0..60_000 {
            let mut b = good.clone();
            for _ in 0..1 + r(6) {
                let l = b.len();
                match r(4) {
                    0 => b[l - 1 - r(l.min(260))] = r(256) as u8,
                    1 => b[r(l)] ^= 1 << r(8),
                    2 => b[r(l)] = 255,
                    _ => {
                        let a = r(l - 4);
                        b[a..a + 4].fill(255)
                    }
                }
            }
            f.write_all_at(&b, 0).unwrap();
            if let Ok(all) = list(&f, b.len() as u64) {
                let mut total = 0;
                for e in all {
                    if let Ok(b) = bytes(&f, e.start, e.packed, e.size, e.squeezed) {
                        total += b.len();
                        kind(&b).inspect(|k| {
                            too_big_to_show(k, &b);
                        });
                    }
                }
                assert!(total <= b.len(), "a damaged file grew")
            }
        }
    }
    #[test]
    fn a_page_that_grows_is_refused() {
        let small = miniz_oxide::deflate::compress_to_vec(&vec![0; 5 << 20], 9);
        let f = on_disk(&small);
        assert!(bytes(&f, 0, small.len() as u64, 1000, true).is_err());
        assert_eq!(bytes(&f, 0, small.len() as u64, 5 << 20, true).unwrap().len(), 5 << 20)
    }
    #[test]
    fn a_picture_that_claims_to_be_enormous_is_left_out() {
        let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        p.extend(100_000u32.to_be_bytes());
        p.extend(100_000u32.to_be_bytes());
        assert!(too_big_to_show("image/png", &p));
        assert_eq!(kind(b"<svg><script>"), None)
    }
    #[test]
    fn pages_sort_the_way_people_count() {
        let mut a = ["page 10", "page 2", "Page 1", "page 002b", "cover"];
        a.sort_by(|a, b| in_order(a, b));
        assert_eq!(a, ["cover", "Page 1", "page 2", "page 002b", "page 10"]);
        let mut r = dice(5);
        let names: Vec<String> =
            (0..60).map(|_| (0..r(6)).map(|_| ['0', '1', '9', 'a', 'B', ' '][r(6)]).collect()).collect();
        for a in &names {
            for b in &names {
                assert_eq!(in_order(a, b), in_order(b, a).reverse());
                for c in &names {
                    if in_order(a, b).is_le() && in_order(b, c).is_le() {
                        assert!(in_order(a, c).is_le(), "{a} {b} {c}")
                    }
                }
            }
        }
    }
}
