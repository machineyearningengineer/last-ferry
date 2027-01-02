//! Your place, the way KOReader syncs it (KOSync). It names a book by part of its MD5 and counts pages in an order of its own.
//! Who's asking is for the caller to check, before it answers and before it says what was wrong.
extern crate alloc;
use crate::head::Top;
use alloc::string::String;
use core::cmp::Ordering;

/// The most an app may say about one place.
pub const MOST: u64 = 16 << 10;

/// One thing an app can ask about places.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    /// Whether its password works.
    Known,
    /// Where you are in this book.
    Get {
        /// What the app calls the book.
        book: String,
    },
    /// Where you are now, said in this many bytes after the request.
    Put {
        /// How many.
        size: u64,
    },
}
/// A question that makes sense. It isn't a reason to answer it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asked {
    /// What they want.
    pub ask: Ask,
    /// The MD5 of the password, in hex. It's all the app sends.
    pub key: String,
    /// They may ask something else on this line.
    pub stay: bool,
}

/// Reads the top of a request. Nothing, if it isn't about a place, or came without a password.
pub fn asked(head: &[u8]) -> Option<Asked> {
    let top = Top::read(head)?;
    let ask = match (top.method, top.path.strip_prefix("/opds/")?, top.size) {
        ("GET", "users/auth", 0) => Ask::Known,
        ("PUT", "syncs/progress", size @ 1..=MOST) => Ask::Put { size },
        ("GET", path, 0) => Ask::Get { book: book(path.strip_prefix("syncs/progress/")?)? },
        _ => return None,
    };
    Some(Asked { ask, key: book(top.one("x-auth-key")?)?, stay: top.stay })
}
/// An MD5, in hex. That's also how an app names a book.
pub fn book(text: &str) -> Option<String> {
    (text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| text.into())
}

/// Where KOReader looks in a file to name it: 1 KB at each of these, until one is past the end.
pub const LOOKS: [u64; 12] =
    [0, 1 << 10, 1 << 12, 1 << 14, 1 << 16, 1 << 18, 1 << 20, 1 << 22, 1 << 24, 1 << 26, 1 << 28, 1 << 30];
/// How much it reads at each.
pub const LOOK: u64 = 1 << 10;

/// Whether KOReader counts a file in a CBZ as a page. It goes by the end of the name.
pub fn counts(name: &str) -> bool {
    const ENDS: [&str; 22] = [
        "bmp", "gif", "hdp", "j2k", "jb2", "jbig2", "jp2", "jpeg", "jpg", "jpx", "jxr", "pam", "pbm", "pgm", "pkm",
        "png", "pnm", "ppm", "tif", "tiff", "wdp", "webp",
    ];
    name.rsplit_once('.').is_some_and(|(_, end)| ENDS.iter().any(|one| end.eq_ignore_ascii_case(one)))
}
/// The order it puts them in: capitals are the same as small letters, a run of digits is one number, and everything else,
/// a slash too, goes by its byte. Ferry puts `p1` before `p`, so the two can differ.
pub fn order(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        let (Some((x, more_a)), Some((y, more_b))) = (step(a), step(b)) else { return a.len().cmp(&b.len()) };
        // A number is only a number beside another one.
        let both = a.first().is_some_and(u8::is_ascii_digit) && b.first().is_some_and(u8::is_ascii_digit);
        let (x, y, after) = if both {
            (x, y, (more_a, more_b))
        } else {
            (one(a), one(b), (a.get(1..).unwrap_or_default(), b.get(1..).unwrap_or_default()))
        };
        match x.cmp(&y) {
            Ordering::Equal => (a, b) = after,
            other => return other,
        }
    }
}
fn one(text: &[u8]) -> u64 {
    text.first().map_or(0, |b| b.to_ascii_uppercase().into())
}
/// The number this starts with, or its first byte, and what comes after that.
fn step(text: &[u8]) -> Option<(u64, &[u8])> {
    let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return Some((one(text), text.get(1..)?));
    }
    let (run, rest) = text.split_at_checked(digits)?;
    Some((run.iter().fold(0, |n: u64, b| n.saturating_mul(10).saturating_add(u64::from(b - b'0'))), rest))
}
