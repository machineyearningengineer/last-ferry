//! Fingerprints. A page is named after its own bytes, so a changed page has a different name.
use core::fmt;
use sha2::{Digest, Sha256};

/// The SHA-256 of some bytes. Written as 64 lower-case hex letters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Print([u8; 32]);

impl Print {
    /// The fingerprint of these bytes.
    pub fn of(bytes: &[u8]) -> Print {
        Print(Sha256::digest(bytes).into())
    }
    /// One that was worked out earlier and saved.
    pub const fn from_bytes(raw: [u8; 32]) -> Print {
        Print(raw)
    }
    /// For saving.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    /// Reads 64 lower-case hex letters. There is only one way to write each fingerprint.
    pub fn read(text: &str) -> Option<Print> {
        let (pairs, rest) = text.as_bytes().as_chunks::<2>();
        let mut raw = [0; 32];
        if pairs.len() != raw.len() || !rest.is_empty() {
            return None;
        }
        for (byte, [high, low]) in raw.iter_mut().zip(pairs) {
            *byte = digit(*high)?.checked_mul(16)?.checked_add(digit(*low)?)?;
        }
        Some(Print(raw))
    }
}
fn digit(letter: u8) -> Option<u8> {
    match letter {
        b'0'..=b'9' => letter.checked_sub(b'0'),
        b'a'..=b'f' => letter.checked_sub(b'a' - 10),
        _ => None,
    }
}
impl fmt::Display for Print {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}
/// Prints it, saves it and reads it back as the text people see, so there's only ever one way to write it.
macro_rules! as_text {
    ($name:ident, $wrong:literal) => {
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(self, f)
            }
        }
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<$name, D::Error> {
                let text = <alloc::string::String as serde::Deserialize>::deserialize(d)?;
                $name::read(&text).ok_or_else(|| serde::de::Error::custom($wrong))
            }
        }
    };
}
pub(crate) use as_text;
as_text!(Print, "not a fingerprint");

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Every byte has exactly one spelling, and every other pair of letters is refused.
    #[kani::proof]
    fn hex_has_one_spelling() {
        let (high, low): (u8, u8) = (kani::any(), kani::any());
        let letters = b"0123456789abcdef";
        if let (Some(h), Some(l)) = (digit(high), digit(low)) {
            assert!(h < 16 && l < 16);
            assert_eq!(letters[usize::from(h)], high);
            assert_eq!(letters[usize::from(l)], low);
        }
        let any: u8 = kani::any();
        kani::assume(any < 16);
        assert_eq!(digit(letters[usize::from(any)]), Some(any));
    }
}
