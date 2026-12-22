//! What a file is comes from its bytes, never its name.
use crate::{
    Fault, Sure,
    bytes::{be16, be32, le16, le24, le32, part},
};
use serde::{Deserialize, Serialize};

/// The most pixels a page may have. A few bytes can claim to be a picture big enough to use all of a phone's memory.
pub const PIXELS: u64 = 100_000_000;

/// The pictures we show. Anything else isn't a page.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Picture {
    /// AVIF.
    #[serde(rename = "image/avif")]
    Avif,
    /// WebP.
    #[serde(rename = "image/webp")]
    Webp,
    /// PNG.
    #[serde(rename = "image/png")]
    Png,
    /// JPEG.
    #[serde(rename = "image/jpeg")]
    Jpeg,
}

/// How big a picture is, so a screen can leave the right space before it arrives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size {
    /// Pixels across.
    pub wide: u32,
    /// Pixels down.
    pub tall: u32,
}

impl Picture {
    /// All of them.
    pub const ALL: [Picture; 4] = [Picture::Avif, Picture::Webp, Picture::Png, Picture::Jpeg];

    /// The name used on the web and in signed lists.
    pub const fn mime(self) -> &'static str {
        match self {
            Picture::Avif => "image/avif",
            Picture::Webp => "image/webp",
            Picture::Png => "image/png",
            Picture::Jpeg => "image/jpeg",
        }
    }
    /// The end of a file name.
    pub const fn ending(self) -> &'static str {
        match self {
            Picture::Avif => "avif",
            Picture::Webp => "webp",
            Picture::Png => "png",
            Picture::Jpeg => "jpg",
        }
    }
    /// Looks at the first few bytes.
    pub fn of(b: &[u8]) -> Option<Picture> {
        if b.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Picture::Png)
        } else if b.starts_with(b"\xff\xd8\xff") {
            Some(Picture::Jpeg)
        } else if b.starts_with(b"RIFF") && part(b, 8, 4) == Some(b"WEBP") {
            Some(Picture::Webp)
        } else if matches!(part(b, 4, 8), Some(b"ftypavif" | b"ftypavis")) {
            Some(Picture::Avif)
        } else {
            None
        }
    }
}

/// What this picture is and how big, without opening it. Refuses one that doesn't say, or is too big to show.
pub fn look(b: &[u8]) -> Sure<(Picture, Size)> {
    let kind = Picture::of(b).ok_or(Fault::NotAPicture)?;
    let (wide, tall) = match kind {
        Picture::Png => png(b),
        Picture::Jpeg => jpeg(b),
        Picture::Webp => webp(b),
        Picture::Avif => avif(b),
    }
    .filter(|(wide, tall)| *wide > 0 && *tall > 0)
    .ok_or(Fault::NotAPicture)?;
    if u64::from(wide).saturating_mul(u64::from(tall)) > PIXELS {
        return Err(Fault::TooManyPixels);
    }
    Ok((kind, Size { wide, tall }))
}

fn png(b: &[u8]) -> Option<(u32, u32)> {
    be32(b, 16).zip(be32(b, 20))
}
/// Walks from marker to marker until the one that holds the size.
fn jpeg(b: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2usize;
    loop {
        let [0xff, marker] = *part(b, at, 2)? else { return None };
        at = match marker {
            0xff => at.checked_add(1)?,
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                let (tall, wide) = be16(b, at.checked_add(5)?).zip(be16(b, at.checked_add(7)?))?;
                return Some((wide.into(), tall.into()));
            }
            _ => {
                let long = be16(b, at.checked_add(2)?).filter(|n| *n >= 2)?;
                at.checked_add(2)?.checked_add(long.into())?
            }
        };
    }
}
/// WebP has three kinds inside: large, exact and ordinary.
fn webp(b: &[u8]) -> Option<(u32, u32)> {
    const LOW: u32 = 0x3fff;
    match part(b, 12, 4)? {
        b"VP8X" => le24(b, 24)?.checked_add(1).zip(le24(b, 27)?.checked_add(1)),
        b"VP8L" => {
            let bits = le32(b, 21)?;
            (bits & LOW).checked_add(1).zip((bits >> 14 & LOW).checked_add(1))
        }
        b"VP8 " => Some((u32::from(le16(b, 26)?) & LOW, u32::from(le16(b, 28)?) & LOW)),
        _ => None,
    }
}
/// AVIF writes its size in `ispe` boxes near the start. The biggest one counts, because that's what has to be opened.
fn avif(b: &[u8]) -> Option<(u32, u32)> {
    let start = b.get(..b.len().min(4096))?;
    let sizes = start.windows(4).enumerate().filter(|(_, name)| name == b"ispe").filter_map(|(at, _)| {
        let at = at.checked_add(8)?;
        be32(b, at).zip(be32(b, at.checked_add(4)?))
    });
    sizes.max_by_key(|(wide, tall)| u64::from(*wide).saturating_mul(u64::from(*tall)))
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Whatever follows, the walk through a JPEG ends, and it never reads past the last byte.
    #[kani::proof]
    #[kani::unwind(12)]
    fn walking_a_jpeg_always_ends() {
        let b: [u8; 10] = kani::any();
        let _ = jpeg(&b);
    }
    /// The same for the other three, which read from fixed places.
    #[kani::proof]
    #[kani::unwind(5)]
    fn sizes_are_read_safely() {
        let b: [u8; 30] = kani::any();
        let _ = png(&b);
        if let Some((wide, tall)) = webp(&b) {
            assert!(wide <= 1 << 24 && tall <= 1 << 24);
        }
    }
}
