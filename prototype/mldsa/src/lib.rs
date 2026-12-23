//! ML-DSA-65 for web pages. No browser we tried has it built in. `prototype/keys.js` is the only thing that calls this.
//!
//! The page writes into one shared tray, calls a function, and reads the answer from the start of the same tray.
#![cfg(target_arch = "wasm32")]
#![no_std]
#![allow(unsafe_code)]
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
use ml_dsa::{EncodedSignature, EncodedVerifyingKey, KeyExport, Keypair, MlDsa65, Signature, SigningKey, VerifyingKey};

/// Says which kind of signature this is half of. It's fixed by RFC 10073.
const LABEL: &[u8] = b"COMPSIG-MLDSA65-Ed25519-SHA512";
const SEED: usize = 32;
const KEY: usize = 1952;
const SIGNATURE: usize = 3309;
/// Room for a public key, a signature and the most RFC 10073 ever asks to have signed.
static TRAY: [AtomicU8; 8192] = [const { AtomicU8::new(0) }; 8192];

/// Where the tray is.
#[unsafe(no_mangle)]
pub extern "C" fn tray() -> *const AtomicU8 {
    TRAY.as_ptr()
}
/// Seed in, public key out.
#[unsafe(no_mangle)]
pub extern "C" fn key() {
    put(&secret().verifying_key().to_bytes());
}
/// Seed then message in, signature out. The same message always gets the same signature.
#[unsafe(no_mangle)]
pub extern "C" fn sign(long: usize) -> bool {
    let said = take::<128>(SEED);
    let signed = said.get(..long).and_then(|m| secret().expanded_key().sign_deterministic(m, LABEL).ok());
    signed.map(|s| put(&s.encode())).is_some()
}
/// Public key, then signature, then message in. True only if they belong together.
#[unsafe(no_mangle)]
pub extern "C" fn check(long: usize) -> bool {
    let key = VerifyingKey::<MlDsa65>::decode(&EncodedVerifyingKey::<MlDsa65>::from(take::<KEY>(0)));
    let signature = Signature::<MlDsa65>::decode(&EncodedSignature::<MlDsa65>::from(take::<SIGNATURE>(KEY)));
    let said = take::<128>(KEY + SIGNATURE);
    signature.zip(said.get(..long)).is_some_and(|(s, m)| key.verify_with_context(m, LABEL, &s))
}
fn secret() -> SigningKey<MlDsa65> {
    SigningKey::from_seed(&take::<SEED>(0).into())
}
fn take<const N: usize>(from: usize) -> [u8; N] {
    let mut out = [0; N];
    out.iter_mut().zip(TRAY.iter().skip(from)).for_each(|(to, b)| *to = b.load(Relaxed));
    out
}
fn put(raw: &[u8]) {
    raw.iter().zip(&TRAY).for_each(|(b, to)| to.store(*b, Relaxed));
}
#[panic_handler]
fn stop(_: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}
