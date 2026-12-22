//! Keys and signatures, with Ed25519. A publisher is a key, not a website.
use crate::{Fault, Sure};
use alloc::{string::String, vec::Vec};
use core::fmt;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize, de};

/// Who somebody is. Written as 43 letters of base64url.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PublicKey([u8; 32]);

impl PublicKey {
    /// Reads the 43 letters.
    pub fn read(text: &str) -> Option<PublicKey> {
        from_letters(text)?.try_into().ok().map(PublicKey)
    }
    /// Agrees only if this key signed exactly these bytes. Weak keys and second spellings of a signature are refused.
    pub fn check(&self, said: &[u8], signature: &str) -> Sure<()> {
        let sure = || {
            let signature = Signature::from_slice(&from_letters(signature)?).ok()?;
            VerifyingKey::from_bytes(&self.0).ok()?.verify_strict(said, &signature).ok()
        };
        sure().ok_or(Fault::NotSigned)
    }
}
impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&letters(&self.0))
    }
}
impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl Serialize for PublicKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for PublicKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<PublicKey, D::Error> {
        PublicKey::read(&String::deserialize(d)?).ok_or_else(|| de::Error::custom("not a key"))
    }
}

/// Lets somebody publish as themselves. It can't be printed, and it's wiped from memory when dropped.
pub struct SecretKey(SigningKey);

impl SecretKey {
    /// From 32 bytes that must come from the computer's own source of randomness.
    pub fn from_bytes(raw: &[u8; 32]) -> SecretKey {
        SecretKey(SigningKey::from_bytes(raw))
    }
    /// The half everybody can know.
    pub fn public(&self) -> PublicKey {
        PublicKey(self.0.verifying_key().to_bytes())
    }
    /// A signature over exactly these bytes.
    pub fn sign(&self, said: &[u8]) -> String {
        letters(&self.0.sign(said).to_bytes())
    }
}

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn letters(raw: &[u8]) -> String {
    let mut out = String::with_capacity(raw.len().saturating_mul(4).div_ceil(3));
    for three in raw.chunks(3) {
        let mut group = [0; 4];
        group.iter_mut().skip(1).zip(three).for_each(|(to, from)| *to = *from);
        let bits = u32::from_be_bytes(group);
        for shift in [18, 12, 6, 0].iter().take(three.len().saturating_add(1)) {
            let six = usize::try_from(bits >> shift & 63).unwrap_or(0);
            out.push(char::from(ABC.get(six).copied().unwrap_or(b'A')));
        }
    }
    out
}
/// One spelling only, so two different texts can never mean the same key.
fn from_letters(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for four in text.as_bytes().chunks(4) {
        let mut bits = 0;
        for (letter, shift) in four.iter().zip([18, 12, 6, 0]) {
            bits |= six(*letter)? << shift;
        }
        let whole = four.len().checked_sub(1).filter(|n| *n > 0)?;
        let [_, group @ ..] = bits.to_be_bytes();
        let (keep, spare) = group.split_at_checked(whole)?;
        if spare.iter().any(|b| *b != 0) {
            return None;
        }
        out.extend(keep);
    }
    Some(out)
}
fn six(letter: u8) -> Option<u32> {
    let (from, first) = match letter {
        b'A'..=b'Z' => (b'A', 0),
        b'a'..=b'z' => (b'a', 26),
        b'0'..=b'9' => (b'0', 52),
        b'-' => return Some(62),
        b'_' => return Some(63),
        _ => return None,
    };
    u32::from(letter.checked_sub(from)?).checked_add(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn letters_and_back(raw: Vec<u8>) {
            prop_assert_eq!(from_letters(&letters(&raw)), Some(raw));
        }
        #[test]
        fn one_spelling_only(text in "[A-Za-z0-9_-]{0,20}") {
            if let Some(raw) = from_letters(&text) {
                prop_assert_eq!(letters(&raw), text);
            }
        }
    }

    #[test]
    fn a_letter_left_over_is_refused() {
        assert_eq!(from_letters("AAAA").map(|b| b.len()), Some(3));
        assert_eq!(from_letters("AAAAA"), None);
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Reading a letter is the exact opposite of writing one, for all 256 bytes.
    #[kani::proof]
    fn six_is_the_opposite_of_abc() {
        let letter: u8 = kani::any();
        match six(letter) {
            Some(n) => assert_eq!(ABC[n as usize], letter),
            None => assert!(!(letter.is_ascii_alphanumeric() || letter == b'-' || letter == b'_')),
        }
    }
}
