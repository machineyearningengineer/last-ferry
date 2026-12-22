//! Numbers out of bytes. Asking past the end gives nothing, never a crash.

pub(crate) fn part(b: &[u8], at: usize, n: usize) -> Option<&[u8]> {
    b.get(at..at.checked_add(n)?)
}
fn exactly<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    part(b, at, N)?.try_into().ok()
}
pub(crate) fn le16(b: &[u8], at: usize) -> Option<u16> {
    exactly(b, at).map(u16::from_le_bytes)
}
pub(crate) fn le24(b: &[u8], at: usize) -> Option<u32> {
    exactly(b, at).map(|[x, y, z]| u32::from_le_bytes([x, y, z, 0]))
}
pub(crate) fn le32(b: &[u8], at: usize) -> Option<u32> {
    exactly(b, at).map(u32::from_le_bytes)
}
pub(crate) fn be16(b: &[u8], at: usize) -> Option<u16> {
    exactly(b, at).map(u16::from_be_bytes)
}
pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    exactly(b, at).map(u32::from_be_bytes)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Any place in any bytes: an answer from inside them, or nothing.
    #[kani::proof]
    fn reading_never_leaves_the_bytes() {
        let b: [u8; 8] = kani::any();
        let (at, n): (usize, usize) = (kani::any(), kani::any());
        match part(&b, at, n) {
            Some(p) => assert!(p.len() == n && at <= 8 && n <= 8 - at),
            None => assert!(at > 8 || n > 8 - at),
        }
        assert_eq!(le32(&b, at).is_some(), at <= 4);
        assert_eq!(be16(&b, at).is_some(), at <= 6);
        assert_eq!(le24(&b, at).is_some(), at <= 5);
    }
}
