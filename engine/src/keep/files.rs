//! How many pages have arrived, from a server that can't say how big its file will be.

/// Counts the files in a zip as it goes by.
#[derive(Default)]
pub(super) struct Files {
    seen: u32,
    /// The last few bytes, because a mark can be cut in two.
    last: Vec<u8>,
}
impl Files {
    pub(super) fn more(&mut self, new: &[u8]) -> u32 {
        const MARK: &[u8] = b"PK\x03\x04";
        let ends = [self.last.as_slice(), new.get(..MARK.len() - 1).unwrap_or(new)].concat();
        let count = |raw: &[u8]| raw.windows(MARK.len()).filter(|w| *w == MARK).count() as u32;
        self.seen += count(&ends) + count(new);
        let tail = [self.last.as_slice(), new.get(new.len().saturating_sub(MARK.len() - 1)..).unwrap_or(new)].concat();
        self.last = tail.get(tail.len().saturating_sub(MARK.len() - 1)..).unwrap_or(&tail).to_vec();
        self.seen
    }
}
#[test]
fn files_are_counted_however_the_zip_is_cut() {
    let raw = b"PK\x03\x04onePK\x03\x04twoPKPK\x03\x04";
    for size in 1..raw.len() + 1 {
        let mut files = Files::default();
        raw.chunks(size).for_each(|some| _ = files.more(some));
        assert_eq!(files.seen, 3, "in pieces of {size}");
    }
}
