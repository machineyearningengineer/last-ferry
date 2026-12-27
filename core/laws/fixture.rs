use ferry_core::{Kind, Print, format::File};

pub(super) fn file(kind: &str, bytes: u64) -> File {
    File {
        print: Print::of(b"a"),
        kind: Kind::read(kind).unwrap(),
        bytes,
        wide: None,
        tall: None,
        alt: None,
        whole: None,
    }
}
