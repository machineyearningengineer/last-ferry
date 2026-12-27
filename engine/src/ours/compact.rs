// A CBOR sequence. The first item is the version. Each remaining item is
// a definite five-field row. No general-purpose tree or length-based allocation.
use super::{Fact, Fault, R};
use minicbor::{Decoder, Encoder};

pub(super) const MAX_ROWS: usize = 65_536;
pub(super) const VERSION: u8 = 2;

// The tag numbers are permanent. Unrecognised names keep their original text.
pub(super) const NAMES: [&str; 5] = ["place", "done", "mark", "now", "when"];

pub(super) fn write(f: &Fact, out: &mut Vec<u8>) -> R<()> {
    let mut e = Encoder::new(out);
    e.array(5)?.bytes(&f.about)?;
    if let Some(tag) = NAMES.iter().position(|&name| name == f.what) {
        e.u8(tag as u8)?;
    } else {
        e.str(&f.what)?;
    }
    e.i64(f.spot)?.str(&f.value)?.i64(f.at)?;
    Ok(())
}

pub(super) fn read(bytes: &[u8]) -> R<Vec<Fact>> {
    let mut d = Decoder::new(bytes);
    let mut facts = Vec::new();
    while d.position() < bytes.len() {
        if d.array()? != Some(5) || facts.len() >= MAX_ROWS {
            return Err(Fault::BadList.into());
        }
        let about = d.bytes()?;
        let what = match d.datatype()? {
            minicbor::data::Type::String => d.str()?,
            _ => *NAMES.get(usize::from(d.u8()?)).ok_or(Fault::BadList)?,
        };
        let (spot, value, at) = (d.i64()?, d.str()?, d.i64()?);
        if !Fact::within_limits(about, what, value, at) {
            return Err(Fault::BadList.into());
        }
        let fact = Fact { about: about.into(), what: what.into(), spot, value: value.into(), at };
        facts.push(fact);
    }
    if facts.is_empty() {
        return Err(Fault::BadList.into());
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ours::{MOST, Ours, PushFormat};

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn either_encoding_preserves_the_same_facts(
            about in prop::collection::vec(any::<u8>(), 0..=64),
            what in prop_oneof![prop::sample::select(NAMES.to_vec()).prop_map(str::to_owned), ".{0,4}"],
            spot in any::<i64>(),
            value in ".{0,125}",
            at in 0i64..1 << 53,
        ) {
            let ours = Ours::from(&[5;32]).unwrap();
            let facts = [place(), Fact { about, what, spot, value, at }];
            for format in [PushFormat::Json, PushFormat::Cbor] {
                let mut got = vec![];
                ours.push(facts.iter(), MOST as usize, format, |b| {
                    got.extend(ours.open(b.to_vec())?);
                    Ok(())
                }).unwrap();
                prop_assert_eq!(got.as_slice(), facts.as_slice());
            }
        }
    }

    fn place() -> Fact {
        Fact { about: vec![0xaa], what: "place".into(), spot: 0, value: "7".into(), at: 42 }
    }

    #[test]
    fn wire_examples_and_bad_rows() -> R<()> {
        let mut row = vec![];
        write(&place(), &mut row)?;
        assert_eq!(row, [0x85, 0x41, 0xaa, 0, 0, 0x61, b'7', 0x18, 42]);
        assert_eq!(read(&row)?, [place()]);
        assert!(read(&row.repeat(MAX_ROWS + 1)).is_err());
        for (tag, name) in ["place", "done", "mark", "now", "when"].iter().enumerate() {
            row[3] = tag as u8;
            assert_eq!(read(&row)?[0].what, *name);
        }
        row[3] = 0;
        for end in 0..row.len() {
            assert!(read(&row[..end]).is_err());
        }
        for tail in [&[0xff][..], &[0x9f, 0xff], &[0x85, 0x40, 0x05, 0, 0x60, 0], &[0x85, 0x5a, 0xff, 0xff, 0xff, 0xff]]
        {
            assert!(read(&[row.as_slice(), tail].concat()).is_err());
        }
        for bad in [
            Fact { about: vec![1; 65], ..place() },
            Fact { what: "a".repeat(17), ..place() },
            Fact { value: "海".repeat(167), ..place() },
            Fact { at: 1 << 53, ..place() },
        ] {
            row.clear();
            write(&bad, &mut row)?;
            assert!(read(&row).is_err());
        }
        Ok(())
    }

    #[test]
    fn binary_notes_are_bounded_and_never_replace_folder_notes() -> R<()> {
        let ours = Ours::from(&[2; 32])?;
        let mut facts = vec![place()];
        for what in ["done", "mark", "now", "when", "unknown"] {
            facts.push(Fact { what: what.into(), spot: 2, value: String::new(), ..place() });
        }
        facts.push(Fact { what: "unknown".into(), value: "海".repeat(166), spot: -4, ..place() });
        let limit = 16 + 1 + 9;
        assert!(ours.push(facts.iter(), limit - 1, PushFormat::Cbor, |_| panic!("too big")).is_err());
        let mut count = 0;
        ours.push(facts[..1].iter(), limit, PushFormat::Cbor, |b| {
            assert_eq!(b.len(), limit);
            count += 1;
            Ok(())
        })?;
        assert_eq!(count, 1);
        ours.push(facts.iter(), MOST as usize, PushFormat::Cbor, |b| {
            assert_eq!(ours.open(b.to_vec())?, facts);
            assert!(ours.look_in(b.to_vec()).is_err());
            let mut broken = b.to_vec();
            broken[0] ^= 1;
            assert!(ours.open(broken).is_err());
            Ok(())
        })?;
        let mut batches = vec![];
        ours.push(std::iter::repeat_n(&facts[0], MAX_ROWS + 1), MOST as usize, PushFormat::Cbor, |b| {
            batches.push(ours.open(b.to_vec())?.len());
            Ok(())
        })?;
        assert_eq!(batches, [MAX_ROWS, 1]);
        Ok(())
    }
}
