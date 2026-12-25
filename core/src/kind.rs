//! What kind of thing a file is, in the publisher's words. A list can hold kinds that nobody had thought of when this was
//! written, so a word that's new to us isn't wrong. It only means this version can't open the file.
use crate::{Picture, format::File};
use alloc::{borrow::ToOwned, string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// The longest name a kind may have, in bytes.
pub const LONGEST: usize = 100;
/// The most bytes one entry in a list may have. Anything longer is cut into pieces.
pub const ENTRY: u64 = 64 << 20;
/// Every piece has exactly this many bytes, except the last. So whoever cuts the same file gets the same pieces.
pub const PIECE: u64 = 16 << 20;

/// A kind, such as `image/webp` or `application/pdf`. Only a well-formed name can be one.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Kind(String);
impl Kind {
    /// Two short words with a slash between them, in small letters and nothing after. So one kind has one spelling.
    pub fn read(name: &str) -> Option<Kind> {
        let (family, one) = name.split_once('/')?;
        (name.len() <= LONGEST && word(family) && word(one)).then(|| Kind(name.to_owned()))
    }
    /// The name, as it's signed.
    pub fn name(&self) -> &str {
        &self.0
    }
    /// The picture it is, if it's one we can show.
    pub fn picture(&self) -> Option<Picture> {
        Picture::ALL.into_iter().find(|p| p.mime() == self.0)
    }
    /// The end of a file name. A kind we can't open gets one that no program opens by itself.
    pub fn ending(&self) -> &'static str {
        self.picture().map_or("bin", Picture::ending)
    }
}
impl From<Picture> for Kind {
    fn from(picture: Picture) -> Kind {
        Kind(picture.mime().to_owned())
    }
}
impl TryFrom<String> for Kind {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Kind, &'static str> {
        Kind::read(&name).ok_or("a kind is two short words with a slash between them")
    }
}
impl From<Kind> for String {
    fn from(kind: Kind) -> String {
        kind.0
    }
}
fn word(word: &str) -> bool {
    let plain = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    word.as_bytes().first().is_some_and(plain) && word.bytes().all(|c| plain(&c) || b"+-._".contains(&c))
}

/// The things in a release, in order. Most are one entry. A long file is a run of entries, and the first one says what
/// they make together. `None` is a run that doesn't add up.
pub fn things(files: &[File]) -> Option<Vec<&[File]>> {
    let (mut left, mut out) = (files, Vec::new());
    while let Some(first) = left.first() {
        let (thing, rest) =
            left.split_at_checked(first.whole.as_ref().map_or(Some(1), |whole| pieces(whole.bytes))?)?;
        if let Some(whole) = &first.whole {
            let (last, full) = thing.split_last()?;
            let even = full.iter().all(|p| p.bytes == PIECE) && last.bytes == rest_of(whole.bytes);
            let alike = first.kind.picture().is_none() && thing.iter().all(|p| p.kind == first.kind);
            if !even || !alike || thing.iter().skip(1).any(|p| p.whole.is_some()) {
                return None;
            }
        }
        out.push(thing);
        left = rest;
    }
    Some(out)
}
/// How many pieces a file this long has. One that fits in an entry is never cut, so there's one way to list each file.
fn pieces(bytes: u64) -> Option<usize> {
    if bytes > ENTRY { usize::try_from(bytes.div_ceil(PIECE)).ok() } else { None }
}
/// What's left for the last piece.
const fn rest_of(bytes: u64) -> u64 {
    match bytes % PIECE {
        0 => PIECE,
        some => some,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// The pieces of any file add up to exactly that file, and the last one is never empty.
    #[kani::proof]
    fn pieces_add_up() {
        let bytes: u64 = kani::any();
        if let Some(n) = pieces(bytes) {
            let (n, last) = (n as u64, rest_of(bytes));
            assert!(n > 4 && last > 0 && last <= PIECE);
            assert!((n - 1) as u128 * PIECE as u128 + last as u128 == bytes as u128);
        } else {
            assert!(bytes <= ENTRY);
        }
    }
}
