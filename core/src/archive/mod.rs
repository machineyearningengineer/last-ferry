//! CBZ files, which are ZIPs full of pictures. Pages are read where they sit, without unpacking the rest.
mod read;
mod write;
pub use read::{Entry, Source, list};
pub use write::Writer;

/// The most files one CBZ may hold.
pub const FILES: usize = 6000;
/// The most bytes one page may be.
pub const PAGE: u64 = 64 << 20;
/// Where the publisher's signed list is kept inside a CBZ.
pub const SEAL: &str = "ferry/release.json";

const HEAD: [u8; 4] = *b"PK\x03\x04";
const BOOK: [u8; 4] = *b"PK\x01\x02";
const END: [u8; 4] = *b"PK\x05\x06";
