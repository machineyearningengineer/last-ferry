//! Pairing by a short code somebody types. Eight digits are few enough to guess, so they're never sent and nothing that is
//! sent helps to guess them. Each try at it needs an answer from the device that shows the code, and that gives only a few.
//!
//! The exchange is CPace over ristretto255 with SHA-512, from draft-irtf-cfrg-cpace-14. `../laws/typed/rules.rs` has its own vectors.
#![no_std]
extern crate alloc;

use alloc::{format, string::String, vec::Vec};
use core::ops::Mul;
use curve25519_dalek::{
    ristretto::{CompressedRistretto, RistrettoPoint},
    scalar::Scalar,
    traits::IsIdentity,
};
use ferry_core::Print;
use sha2::{Digest, Sha512};

/// The doors a code can lead to, counted from the usual one.
pub const DOORS: u8 = 4;
/// How many secrets there are for each place.
pub const SECRETS: u32 = 97_656;
const DSI: &[u8] = b"CPaceRistretto255";
const BLOCK: usize = 128; // of SHA-512

/// A code: eight digits that say which device on this network to ask, and hold a secret the two share.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    digits: String,
    /// Which door it is, from the usual one.
    pub door: u8,
    /// The last number of its address.
    pub last: u8,
}
impl Code {
    /// Nothing, if a code can't lead there.
    pub fn new(secret: u32, door: u8, last: u8) -> Option<Code> {
        let place = u32::from(door).checked_mul(256)?.checked_add(u32::from(last))?;
        let all = secret.checked_mul(1024)?.checked_add(place)?;
        (secret < SECRETS && door < DOORS).then(|| Code { digits: format!("{all:08}"), door, last })
    }
    /// However it was typed: with a space, a dash or neither.
    pub fn read(text: &str) -> Option<Code> {
        let digits: String = text.chars().filter(|c| !matches!(c, ' ' | '-' | '\u{a0}')).collect();
        let all: u32 =
            digits.parse().ok().filter(|_| digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_digit()))?;
        let [_, _, door, last] = all.to_be_bytes();
        let code = Code { digits, door: door % DOORS, last };
        (all.checked_div(1024)? < SECRETS).then_some(code)
    }
    /// The digits alone.
    pub fn digits(&self) -> &str {
        &self.digits
    }
    /// The way people see it.
    pub fn shown(&self) -> String {
        let (first, second) = self.digits.split_at_checked(4).unwrap_or((&self.digits, ""));
        format!("{first} {second}")
    }
}

/// Each part with its length before it, so two lists of parts are never the same bytes.
fn parts(all: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in all {
        let mut left = part.len();
        while left > 127 {
            out.extend(u8::try_from(left % 128).map(|low| low | 128));
            left /= 128;
        }
        out.extend(u8::try_from(left));
        out.extend_from_slice(part);
    }
    out
}

/// One side of the exchange. It's for one line only.
pub struct Side {
    own: Scalar,
    says: Print,
    line: Vec<u8>,
}
impl Side {
    /// `about` is what the code is for, `line` is what only the two ends of this line know, and `random` is new each time.
    pub fn new(code: &[u8], about: &[u8], line: &[u8], random: &[u8; 64]) -> Side {
        let long = parts(&[DSI, code]).len().saturating_add(1);
        let pad = alloc::vec![0; BLOCK.saturating_sub(long)];
        let hash = Sha512::digest(parts(&[DSI, code, &pad, about, line]));
        let own = Scalar::from_bytes_mod_order_wide(random);
        let says = RistrettoPoint::from_uniform_bytes(&hash.into()).mul(own).compress();
        Side { own, says: Print::from_bytes(says.to_bytes()), line: line.into() }
    }
    /// What to send.
    pub fn says(&self) -> Print {
        self.says
    }
    /// What both know once each has heard the other, if both had the same code. `first` is whether this side spoke first.
    /// `who` is whose device answered, so nobody can put another name in.
    pub fn hear(&self, theirs: Print, first: bool, (asks, who): (&[u8], &[u8])) -> Option<Agreed> {
        let point = CompressedRistretto(*theirs.as_bytes()).decompress()?.mul(self.own);
        if point.is_identity() {
            return None;
        }
        let (one, two) = if first { (self.says, theirs) } else { (theirs, self.says) };
        let shared = point.compress().to_bytes();
        let mut all = parts(&[b"CPaceRistretto255_ISK", &self.line, &shared]);
        all.extend(parts(&[one.as_bytes(), asks, two.as_bytes(), who]));
        Some(Agreed(Sha512::digest(all).into()))
    }
}
/// What two devices with the same code agreed on.
pub struct Agreed([u8; 64]);
impl Agreed {
    /// The key itself.
    pub fn as_bytes(&self) -> &[u8; 64] {
        &self.0
    }
    /// What each side shows to prove it had the code. They differ, so neither can be sent back.
    pub fn proof(&self, first: bool) -> Print {
        Print::of(&parts(&[b"ferry typed proof 1", if first { b"asks" } else { b"answers" }, &self.0]))
    }
}
