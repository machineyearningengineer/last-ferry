//! Keys and signatures. A publisher is a key, not a website.
//!
//! Each key is two keys and each signature is two signatures: ML-DSA-65, which a quantum computer can't forge, and
//! Ed25519, which has been attacked for longer. Both have to agree, so a forger has to break both. They're joined the way
//! RFC 10073 says, as `MLDSA65-Ed25519-SHA512`.
use crate::{Fault, Print, Sure, print::as_text};
use alloc::{string::String, vec::Vec};
use core::fmt;
use ed25519_dalek::Signer;
use ml_dsa::{EncodedSignature, EncodedVerifyingKey, KeyExport, Keypair, MlDsa65};
use sha2::{Digest, Sha512};

const LABEL: &[u8] = b"COMPSIG-MLDSA65-Ed25519-SHA512";
/// How much of a full key, and of a signature, is the ML-DSA half. The rest is Ed25519.
const KEY: usize = 1952;
const SIGNATURE: usize = 3309;

/// What both halves really sign: which pair this is, then a fingerprint of the message.
fn meant(said: &[u8]) -> Vec<u8> {
    [b"CompositeAlgorithmSignatures2025", LABEL, &[0], &Sha512::digest(said)].concat()
}

/// Who somebody is: the SHA-256 of their full public key. Written as 43 letters of base64url.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PublicKey([u8; 32]);

impl PublicKey {
    /// Reads the 43 letters.
    pub fn read(text: &str) -> Option<PublicKey> {
        from_letters(text)?.try_into().ok().map(PublicKey)
    }
    /// Agrees only if `full` is this key written out, and both of its halves signed exactly these bytes. Weak keys and
    /// second spellings of a signature are refused.
    pub fn check(&self, said: &[u8], full: &str, signature: &str) -> Sure<()> {
        self.sure(said, full, signature).ok_or(Fault::NotSigned)
    }
    fn sure(&self, said: &[u8], full: &str, signature: &str) -> Option<()> {
        let (full, signature, meant) = (from_letters(full)?, from_letters(signature)?, meant(said));
        if named(&full) != *self {
            return None;
        }
        let (quantum, today) = full.split_at_checked(KEY)?;
        let (first, second) = signature.split_at_checked(SIGNATURE)?;
        let today = ed25519_dalek::VerifyingKey::from_bytes(today.try_into().ok()?).ok()?;
        today.verify_strict(&meant, &ed25519_dalek::Signature::from_slice(second).ok()?).ok()?;
        let quantum = EncodedVerifyingKey::<MlDsa65>::try_from(quantum).ok()?;
        let first = ml_dsa::Signature::decode(&EncodedSignature::<MlDsa65>::try_from(first).ok()?)?;
        ml_dsa::VerifyingKey::<MlDsa65>::decode(&quantum).verify_with_context(&meant, LABEL, &first).then_some(())
    }
}
fn named(full: &[u8]) -> PublicKey {
    PublicKey(*Print::of(full).as_bytes())
}
impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&letters(&self.0))
    }
}
as_text!(PublicKey, "not a key");

/// Lets somebody publish as themselves. It can't be printed, and it's wiped from memory when dropped.
pub struct SecretKey {
    quantum: ml_dsa::SigningKey<MlDsa65>,
    today: ed25519_dalek::SigningKey,
}

impl SecretKey {
    /// From two lots of 32 bytes that must come from the computer's own source of randomness.
    pub fn from_bytes([quantum, today]: [[u8; 32]; 2]) -> SecretKey {
        SecretKey {
            quantum: ml_dsa::SigningKey::from_seed(&quantum.into()),
            today: ed25519_dalek::SigningKey::from_bytes(&today),
        }
    }
    /// The half everybody can know, by name.
    pub fn public(&self) -> PublicKey {
        named(&self.written())
    }
    /// The same, written out in full. It goes beside every signature, so nobody has to look it up.
    pub fn full(&self) -> String {
        letters(&self.written())
    }
    fn written(&self) -> Vec<u8> {
        [self.quantum.verifying_key().to_bytes().as_slice(), self.today.verifying_key().as_bytes()].concat()
    }
    /// A signature over exactly these bytes. The same bytes always get the same one.
    pub fn sign(&self, said: &[u8]) -> Sure<String> {
        let meant = meant(said);
        let first = self.quantum.expanded_key().sign_deterministic(&meant, LABEL).map_err(|_| Fault::NotSigned)?;
        Ok(letters(&[first.encode().as_slice(), &self.today.sign(&meant).to_bytes()].concat()))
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
            bits |= u32::try_from(ABC.iter().position(|a| a == letter)?).ok()? << shift;
        }
        let [_, group @ ..] = bits.to_be_bytes();
        out.extend(group.iter().take(four.len().saturating_sub(1)));
    }
    (letters(&out) == text).then_some(out)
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
