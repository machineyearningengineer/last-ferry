//! Every file here is one a stranger could send.
#![allow(clippy::arithmetic_side_effects, clippy::as_conversions, clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::{
    Fault, Sure,
    archive::{Entry, Source, Writer, list},
};
use proptest::{collection::vec, prelude::*};
use std::cell::Cell;

/// Counts every byte that's asked for, so work can be held to what it returns.
struct Meter<'a>(&'a [u8], Cell<u64>);
impl Source for Meter<'_> {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        self.1.update(|n| n + count);
        self.0.read(start, count)
    }
}

fn make(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut writer, mut out) = (Writer::default(), vec![]);
    for (name, data) in files {
        out.extend(writer.add(name, data).unwrap());
        out.extend(data);
    }
    out.extend(writer.finish().unwrap());
    out
}
fn unpack(cbz: &[u8]) -> Sure<Vec<(String, Vec<u8>)>> {
    list(cbz)?.into_iter().map(|e| Ok((e.name.clone(), e.bytes(cbz)?))).collect()
}
fn files() -> impl Strategy<Value = Vec<(String, Vec<u8>)>> {
    vec(vec(any::<u8>(), 0..2000), 0..20)
        .prop_map(|all| all.into_iter().enumerate().map(|(i, b)| (format!("{:04}.png", i + 1), b)).collect())
}

proptest! {
    #[test]
    fn whatever_goes_in_comes_out(files in files()) {
        prop_assert_eq!(unpack(&make(&files)).unwrap(), files);
    }

    /// Bit 11 says a name is UTF-8. Without it, other readers show 第1話 as nonsense.
    #[test]
    fn names_in_any_language_say_so(name in "\\PC{1,20}[^/]") {
        let cbz = make(&[(name.clone(), vec![1])]);
        prop_assert_eq!(&list(&cbz[..]).unwrap()[0].name, &name);
        let end = cbz.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        prop_assert_eq!([cbz[7] & 8 == 0, cbz[end + 9] & 8 == 0], [name.is_ascii(); 2]);
    }

    /// Listing never touches a page, and reading one page touches only that page.
    #[test]
    fn work_matches_what_it_returns(files in files()) {
        let cbz = make(&files);
        let meter = Meter(&cbz, Cell::new(0));
        let inside = list(&meter).unwrap();
        let names: usize = files.iter().map(|(name, _)| 46 + name.len() + 30).sum();
        prop_assert_eq!(meter.1.take(), 22 + names as u64);
        for entry in inside {
            entry.bytes(&meter).unwrap();
            prop_assert_eq!(meter.1.take(), entry.packed);
        }
    }

    /// Damage it anywhere, any number of times. It says no or gives bytes that were really there. It never grows.
    #[test]
    fn damage_never_crashes_it_or_makes_it_grow(files in files(), hits in vec((any::<prop::sample::Index>(), any::<u8>()), 1..8), near_end: bool) {
        let mut cbz = make(&files);
        let from = if near_end { cbz.len().saturating_sub(200) } else { 0 };
        for (at, to) in hits {
            let at = from + at.index(cbz.len() - from);
            cbz[at] = to;
        }
        if let Ok(inside) = list(&cbz[..]) {
            let whole: usize = inside.iter().filter(|e| !e.squeezed).filter_map(|e| e.bytes(&cbz[..]).ok()).map(|b| b.len()).sum();
            prop_assert!(whole <= cbz.len());
            for e in inside {
                if let Ok(bytes) = e.bytes(&cbz[..]) {
                    prop_assert_eq!(bytes.len() as u64, e.size);
                }
            }
        }
    }

    #[test]
    fn random_bytes_never_crash_it(cbz: Vec<u8>) {
        let _ = unpack(&cbz);
    }
}

#[test]
fn a_page_that_grows_is_refused() {
    let small = miniz_oxide::deflate::compress_to_vec(&vec![0; 5 << 20], 9);
    let entry =
        |size| Entry { name: String::new(), start: 0, packed: small.len() as u64, size, squeezed: true, crc: 0 };
    assert_eq!(entry(1000).bytes(&small[..]), Err(Fault::Damaged));
    assert_eq!(entry(5 << 20).bytes(&small[..]).unwrap().len(), 5 << 20);
}

/// One that's gigabytes long and mostly nothing, as a stranger could send. Only its last bytes are really here.
struct Hollow(u64, Vec<u8>, Cell<u64>);
impl Source for Hollow {
    fn size(&self) -> u64 {
        self.0
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        self.2.update(|n| n + count);
        let from = start.checked_sub(self.0 - self.1.len() as u64)?;
        self.1[..].read(from, count)
    }
}
/// The list of files can claim to be as long as the whole file. It's refused before any of it is read.
#[test]
fn an_endless_list_of_files_is_refused_unread() {
    const LIST: u64 = 16 << 20;
    for (long, fault) in [(LIST, Fault::Damaged), (LIST + 1, Fault::TooMany), (4 << 30, Fault::TooMany)] {
        let mut end = b"PK\x05\x06".to_vec();
        end.resize(22, 0);
        end[10] = 1;
        end[12..16].copy_from_slice(&u32::try_from(long).unwrap_or(u32::MAX).to_le_bytes());
        let hollow = Hollow(4 << 30, end, Cell::new(0));
        assert_eq!(list(&hollow), Err(fault));
        assert!(fault == Fault::Damaged || hollow.2.take() == 22);
    }
}

#[test]
fn it_knows_a_damaged_page_and_never_reads_past_the_pages() {
    let files = [("1.png".into(), vec![1; 50]), ("2.png".into(), vec![2; 50])];
    let mut cbz = make(&files);
    let last = list(&cbz[..]).unwrap().pop().unwrap();
    assert!(last.intact(&[2; 50]) && !last.intact(&[3; 50]));
    let book = cbz.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    assert_eq!(last.start + last.packed, book as u64);
    // One byte longer would run into the list of files.
    for at in [20, 24] {
        cbz[book + 46 + 5 + at] = 51;
    }
    assert_eq!(list(&cbz[..]), Err(Fault::Damaged));
}

#[test]
fn it_opens_one_with_a_comment_at_the_end() {
    let mut cbz = make(&[("1.png".into(), vec![7; 100])]);
    let at = cbz.len() - 2;
    cbz[at..].copy_from_slice(&500u16.to_le_bytes());
    cbz.extend([b'x'; 500]);
    assert_eq!(unpack(&cbz).unwrap()[0].1, vec![7; 100]);
}

#[test]
fn it_says_what_is_wrong() {
    let good = make(&[("1.png".into(), vec![1; 50]), ("2.png".into(), vec![2; 50])]);
    let book = good.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let with = |at: usize, bytes: &[u8]| {
        let mut b = good.clone();
        b[at..at + bytes.len()].copy_from_slice(bytes);
        list(&b[..]).unwrap_err()
    };
    let end = good.len() - 22;
    let second = book + 46 + 5;
    assert_eq!(list(&b"hello"[..]), Err(Fault::NotAnArchive));
    assert_eq!(with(book + 8, &[1]), Fault::Locked);
    assert_eq!(with(book + 10, &[14]), Fault::Unreadable);
    assert_eq!(with(book + 20, &[0, 0, 0, 5, 0, 0, 0, 5]), Fault::TooBig);
    assert_eq!(with(second + 42, &[0; 4]), Fault::Overlap);
    assert_eq!(with(end + 10, &[0xff, 0xff]), Fault::TooLong);
    assert_eq!(with(end + 10, &[0x71, 0x17]), Fault::TooMany);
}

#[test]
fn a_zip_comment_can_contain_the_end_signature() {
    let files = [("1.png".into(), vec![7; 100])];
    let signature = b"PK\x05\x06";
    for (length, offset) in [(4u16, 0), (22, 0), (u16::MAX, 0), (u16::MAX, 65531)] {
        let mut cbz = make(&files);
        let at = cbz.len() - 2;
        cbz[at..].copy_from_slice(&length.to_le_bytes());
        let mut comment = vec![b'x'; usize::from(length)];
        comment[offset..offset + 4].copy_from_slice(signature);
        cbz.extend(comment);
        assert_eq!(unpack(&cbz).unwrap(), files);
    }
}
