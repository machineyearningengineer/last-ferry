//! What a camera or an app wrote inside a picture. It goes out with the page, because the page is signed as it is, so
//! whoever publishes it hears about it first.
use crate::{page, shelf::Shelf};
use ferry_core::{Picture, Print, format::Release};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

/// The most to read in one look. After that Ferry says it hasn't looked at the rest.
const PAGES: usize = 2000;
const BYTES: u64 = 512 << 20;
/// A page never changes, so each is read once while Ferry is open.
static KNOWN: Mutex<Option<HashMap<Print, Option<bool>>>> = Mutex::new(None);
const KEPT: usize = 200_000;

/// How many pages have something like that in them, and whether every page was looked at.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub(super) struct Details {
    pub(super) pages: u64,
    pub(super) all: bool,
}
impl Details {
    pub(super) fn of<'a>(shelf: &Shelf, chosen: impl Iterator<Item = &'a Release>) -> Details {
        Details::within(shelf, chosen, PAGES, BYTES)
    }
    fn within<'a>(shelf: &Shelf, chosen: impl Iterator<Item = &'a Release>, most: usize, bytes: u64) -> Details {
        let (mut seen, mut size, mut told) = (0, 0u64, Details { pages: 0, all: true });
        for file in chosen.flat_map(|release| &release.files).filter(|file| file.kind.picture().is_some()) {
            // It's the same answer whether or not they were read before, so what you look at is what you publish.
            (seen, size) = (seen + 1, size.saturating_add(file.bytes));
            if seen > most || size > bytes {
                told.all = false;
                break;
            }
            let known =
                KNOWN.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|k| k.get(&file.print).copied());
            let read = known.or_else(|| page::local(shelf, &file.print).map(|raw| tells(&raw)));
            if let (None, Some(has)) = (known, read) {
                let mut kept = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
                let kept = kept.get_or_insert_default();
                if kept.len() >= KEPT {
                    kept.clear();
                }
                kept.insert(file.print, has);
            }
            // One that can't be read to its end may still say something, so it doesn't count as looked at.
            let has = read.flatten();
            told.pages += u64::from(has == Some(true));
            told.all &= has.is_some();
        }
        told
    }
    /// What to say before it's public. Nothing, if there's nothing to say.
    pub(super) fn says(self) -> Option<String> {
        let what = "details a camera or an app added, which can include a name or where they were taken";
        match (self.pages, self.all) {
            (0, true) => None,
            (0, false) => Some(format!("Ferry hasn’t looked at every page. Some may hold {what}.")),
            (1, true) => Some(format!("1 page holds {}.", what.replace("they were", "it was"))),
            (n, all) => Some(format!(
                "{}{n} {} {what}.",
                if all { "" } else { "At least " },
                if n == 1 { "page holds" } else { "pages hold" }
            )),
        }
    }
}

/// Whether there's EXIF, XMP, IPTC, a name or a comment in a picture. It only goes from one part to the next, and never past
/// the end. Nothing, if it can't be read that far.
fn tells(b: &[u8]) -> Option<bool> {
    match Picture::of(b) {
        Some(Picture::Jpeg) => jpeg(b),
        Some(Picture::Png) => png(b),
        Some(Picture::Webp) => webp(b),
        Some(Picture::Avif) => avif(b),
        None => None,
    }
}
fn holds(b: &[u8], what: &[u8]) -> bool {
    b.windows(what.len()).any(|some| some == what)
}
fn number<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}
/// Everything comes before the picture itself.
fn jpeg(b: &[u8]) -> Option<bool> {
    let mut at = 2;
    loop {
        let [0xff, mark] = number(b, at)? else { return None };
        match mark {
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            0xd9 | 0xda => return Some(false),
            _ => {
                let size = usize::from(u16::from_be_bytes(number(b, at + 2)?));
                let part = b.get(at + 4..(at + 2).checked_add(size)?)?;
                let exif = mark == 0xe1 && (part.starts_with(b"Exif\0") || part.starts_with(b"http://ns.adobe.com/"));
                if exif || mark == 0xfe && !part.is_empty() || mark == 0xed && holds(part, b"8BIM\x04\x04") {
                    return Some(true);
                }
                at += 2 + size;
            }
        }
    }
}
fn png(b: &[u8]) -> Option<bool> {
    let mut at = 8;
    loop {
        let size = usize::try_from(u32::from_be_bytes(number(b, at)?)).ok()?;
        let kind: [u8; 4] = number(b, at + 4)?;
        let end = (at + 8).checked_add(size)?;
        // One that's cut short still says what it was going to be.
        let part = b.get(at + 8..end.min(b.len()))?;
        let word = part.split(|b| *b == 0).next().unwrap_or_default();
        let text = word == b"XML:com.adobe.xmp"
            || word.starts_with(b"Raw profile type ")
            || [&b"author"[..], b"artist", b"copyright", b"comment", b"description"]
                .contains(&&*word.to_ascii_lowercase());
        if &kind == b"eXIf" || matches!(&kind, b"iTXt" | b"tEXt" | b"zTXt") && text {
            return Some(true);
        }
        if &kind == b"IEND" {
            return Some(false);
        }
        at = end.checked_add(4)?;
    }
}
fn webp(b: &[u8]) -> Option<bool> {
    let mut at = 12;
    loop {
        if at == b.len() {
            return Some(false);
        }
        let kind: [u8; 4] = number(b, at)?;
        if matches!(&kind, b"EXIF" | b"XMP ") {
            return Some(true);
        }
        let size = usize::try_from(u32::from_le_bytes(number(b, at + 4)?)).ok()?;
        at = at.checked_add(8)?.checked_add(size)?.checked_add(size % 2)?;
    }
}
/// The part called `meta` names everything else that's inside.
fn avif(b: &[u8]) -> Option<bool> {
    let mut at = 0;
    loop {
        let size = usize::try_from(u32::from_be_bytes(number(b, at)?)).ok()?;
        let kind: [u8; 4] = number(b, at + 4)?;
        let size = match size {
            0 => b.len().checked_sub(at)?,
            1 => usize::try_from(u64::from_be_bytes(number(b, at + 8)?)).ok()?,
            size => size,
        };
        if &kind == b"meta" {
            let part = b.get(at..at.checked_add(size)?)?;
            return Some(holds(part, b"Exif") || holds(part, b"application/rdf+xml"));
        }
        at = at.checked_add(size.max(8))?;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;

    fn in_jpeg(mark: u8, what: &[u8]) -> Vec<u8> {
        let size = u16::try_from(what.len() + 2).unwrap().to_be_bytes();
        [b"\xff\xd8\xff\xe0\0\x04JF\xff", &[mark][..], &size, what, b"\xff\xda\0\x02Exif\0\0\xff\xd9"].concat()
    }
    fn in_png(kind: &[u8; 4], what: &[u8]) -> Vec<u8> {
        let size = u32::try_from(what.len()).unwrap().to_be_bytes();
        [
            b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR",
            &[0; 17][..],
            b"\0\0\0\x04IDATeXIf\0\0\0\0",
            &size,
            kind,
            what,
            &[0; 4],
            b"\0\0\0\0IEND\0\0\0\0",
        ]
        .concat()
    }
    fn in_webp(kind: &[u8; 4]) -> Vec<u8> {
        [b"RIFF\0\0\0\0WEBPVP8 \x03\0\0\0abc\0", &kind[..], b"\x02\0\0\0ab"].concat()
    }
    fn in_avif(what: &[u8]) -> Vec<u8> {
        let size = u32::try_from(what.len() + 8).unwrap().to_be_bytes();
        [b"\0\0\0\x14ftypavif\0\0\0\0avif", &size[..], b"meta", what, b"\0\0\0\x0cmdatExif"].concat()
    }
    #[test]
    fn what_a_camera_wrote_is_found_in_every_kind_of_picture() {
        for with in [
            in_jpeg(0xe1, b"Exif\0\0II*\0"),
            in_jpeg(0xe1, b"http://ns.adobe.com/xap/1.0/\0<x/>"),
            in_jpeg(0xed, b"Photoshop 3.0\x008BIM\x04\x04\0\0"),
            in_png(b"eXIf", b"II*\0"),
            in_png(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x/>"),
            in_png(b"zTXt", b"Raw profile type exif\0\0"),
            in_png(b"tEXt", b"Author\0Jane Real Name"),
            in_png(b"iTXt", b"Copyright\0\0\0\0\0Jane"),
            in_png(b"tEXt", b"Comment\0at home"),
            in_jpeg(0xfe, b"by Jane"),
            in_webp(b"EXIF"),
            in_webp(b"XMP "),
            in_avif(b"\0\0\0\0infeExif"),
            in_avif(b"\0\0\0\0infemime\0application/rdf+xml"),
        ] {
            assert_eq!(tells(&with), Some(true), "{:?}", String::from_utf8_lossy(&with));
            // Cut anywhere, it's read to its end and no further.
            for end in 0..with.len() {
                tells(&with[..end]);
            }
        }
        for without in [
            in_jpeg(0xe2, b"ICC_PROFILE\0"),
            in_jpeg(0xed, b"Photoshop 3.0\x008BIM\x04\x25\0\0"),
            in_png(b"tEXt", b"Software\0Krita"),
            in_webp(b"ICCP"),
            in_avif(b"\0\0\0\0infeav01"),
        ] {
            assert_eq!(tells(&without), Some(false), "{:?}", String::from_utf8_lossy(&without));
        }
        // One that can't be read to its end hasn't been looked at.
        let (png, webp) = (in_png(b"tEXt", b"Software\0Krita"), in_webp(b"ICCP"));
        for cut in [&b"Exif"[..], &png[..png.len() - 20], &webp[..webp.len() - 1], b"\xff\xd8\xff\xe0\0\x04JF\0\0"] {
            assert_eq!(tells(cut), None, "{:?}", String::from_utf8_lossy(cut));
        }
    }
    #[test]
    fn it_says_so_only_when_theres_something_to_say() {
        let says = |pages, all| Details { pages, all }.says();
        assert_eq!(says(0, true), None);
        assert!(
            says(1, true)
                .unwrap()
                .starts_with("1 page holds details a camera or an app added, which can include a name or where it was")
        );
        assert!(says(3, true).unwrap().starts_with("3 pages hold details"));
        assert!(says(3, false).unwrap().starts_with("At least 3 pages hold"));
        assert!(says(1, false).unwrap().starts_with("At least 1 page holds"));
        assert!(says(0, false).unwrap().starts_with("Ferry hasn’t looked at every page"));
    }
}
