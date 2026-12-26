//! What somebody really has of a release: one bit for each page, lowest bit first. The list says what should be here,
//! and this says what is. It isn't signed, because asking for a page settles it.
use alloc::{vec, vec::Vec};

/// Which pages are here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Have {
    bits: Vec<u8>,
    pages: usize,
}
impl Have {
    /// Nothing yet, of this many pages.
    pub fn none(pages: usize) -> Have {
        Have { bits: vec![0; pages.div_ceil(8)], pages }
    }
    /// All of them.
    pub fn all(pages: usize) -> Have {
        let mut have = Have::none(pages);
        (0..pages).for_each(|n| have.add(n));
        have
    }
    /// What another ferry said about a release with this many pages. One that's the wrong length, or claims pages that
    /// don't exist, is nothing.
    pub fn read(bits: &[u8], pages: usize) -> Option<Have> {
        let have = Have { bits: bits.to_vec(), pages };
        let end = pages.checked_next_multiple_of(8)?;
        (bits.len() == pages.div_ceil(8) && !(pages..end).any(|n| have.has(n))).then_some(have)
    }
    /// The way it's sent.
    pub fn bits(&self) -> &[u8] {
        &self.bits
    }
    /// Page `n` is here, counting from 0. A page that doesn't exist changes nothing.
    pub fn add(&mut self, n: usize) {
        if let Some(byte) = self.bits.get_mut(n / 8).filter(|_| n < self.pages) {
            *byte |= 1 << (n % 8);
        }
    }
    /// Page `n` isn't here after all.
    pub fn remove(&mut self, n: usize) {
        if let Some(byte) = self.bits.get_mut(n / 8) {
            *byte &= !(1 << (n % 8));
        }
    }
    /// Whether page `n` is here.
    pub fn has(&self, n: usize) -> bool {
        self.bits.get(n / 8).is_some_and(|byte| byte >> (n % 8) & 1 == 1)
    }
    /// How many are here.
    pub fn count(&self) -> usize {
        (0..self.pages).filter(|n| self.has(*n)).count()
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    // Two bytes cross the first page boundary. The claimed page count can be any machine word.
    #[kani::proof]
    #[kani::unwind(10)]
    fn two_bytes_claim_only_pages_that_exist() {
        let bytes: [u8; 2] = kani::any();
        let pages: usize = kani::any();
        let parsed = Have::read(&bytes, pages);
        let fits = (9..=16).contains(&pages) && (u32::from(u16::from_le_bytes(bytes)) >> pages) == 0;
        assert_eq!(parsed.is_some(), fits);
    }

    // Every possible starting subset of 16 pages, including requests far beyond the end.
    #[kani::proof]
    #[kani::unwind(10)]
    fn changing_one_page_leaves_every_other_page_alone() {
        let bytes: [u8; 2] = kani::any();
        let (page, other): (usize, usize) = (kani::any(), kani::any());
        let Some(mut have) = Have::read(&bytes, 16) else { unreachable!() };
        let before = have.has(other);
        have.add(page);
        assert_eq!(have.has(page), page < 16);
        assert_eq!(have.has(other), before || (other == page && page < 16));
        have.remove(page);
        assert!(!have.has(page));
        assert_eq!(have.has(other), before && other != page);
    }
}
