use super::{BOOK, END, HEAD, PAGE};
use crate::{Fault, Sure};
use alloc::vec::Vec;

/// Writes an ordinary CBZ that any reader can open. Pictures are already small, so nothing is squeezed twice.
///
/// It hands back bytes for you to put in the file, in order. Add pages in the order they're read.
#[derive(Default)]
pub struct Writer {
    at: u32,
    book: Vec<Vec<u8>>,
}
impl Writer {
    /// What goes in front of this file's own bytes.
    pub fn add(&mut self, name: &str, data: &[u8]) -> Sure<Vec<u8>> {
        let size = u32::try_from(data.len()).ok().filter(|n| u64::from(*n) <= PAGE).ok_or(Fault::TooBig)?;
        let long = u16::try_from(name.len()).map_err(|_| Fault::TooBig)?;
        // Version, whether the name needs more than plain letters, not squeezed, no time, and the first date a ZIP can hold.
        let mut about = Vec::from([20, 0, 0, if name.is_ascii() { 0 } else { 8 }, 0, 0, 0, 0, 0x21, 0]);
        for n in [crc32fast::hash(data), size, size] {
            about.extend(n.to_le_bytes());
        }
        about.extend(long.to_le_bytes());
        about.extend([0; 2]);

        let line = [&BOOK, &[20, 0][..], &about, &[0; 10], &self.at.to_le_bytes(), name.as_bytes()].concat();
        let head = [&HEAD, &about[..], name.as_bytes()].concat();
        let end = u32::try_from(head.len()).ok().and_then(|n| self.at.checked_add(n)?.checked_add(size));
        self.at = end.ok_or(Fault::TooLong)?;
        self.book.push(line);
        Ok(head)
    }
    /// What goes at the very end.
    pub fn finish(self) -> Sure<Vec<u8>> {
        let count = u16::try_from(self.book.len()).map_err(|_| Fault::TooMany)?.to_le_bytes();
        let mut out = self.book.concat();
        let size = u32::try_from(out.len()).map_err(|_| Fault::TooLong)?;
        for piece in [&END[..], &[0; 4], &count, &count, &size.to_le_bytes(), &self.at.to_le_bytes(), &[0; 2]] {
            out.extend(piece);
        }
        Ok(out)
    }
}
