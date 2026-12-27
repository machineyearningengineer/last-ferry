//! What has to be true of every kind of file, and of long ones cut into pieces.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing, clippy::integer_division, clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::{
    Kind, Picture, Print, SecretKey,
    format::{File, Release, Whole},
    kind::{ENTRY, PIECE, things},
    list,
};
use proptest::{collection::vec, prelude::*};

mod fixture;
use fixture::file;
/// A film this long, cut the way everybody cuts it.
fn film(bytes: u64) -> Vec<File> {
    let whole = Some(Whole { print: Print::of(b"film"), bytes });
    let mut all: Vec<File> = (0..bytes / PIECE).map(|_| file("video/mp4", PIECE)).collect();
    all.extend(Some(bytes % PIECE).filter(|last| *last > 0).map(|last| file("video/mp4", last)));
    all[0].whole = whole;
    all
}

proptest! {
    /// A kind nobody has heard of is still a kind, and it has one spelling. Anything else isn't one, so no two lists that
    /// mean the same thing can look different.
    #[test]
    fn a_kind_has_one_spelling(name in "[a-z0-9+._/-]{0,12}|[a-z0-9]{1,3}/[a-z0-9]{1,3}|\\PC{0,20}") {
        let json = serde_json::to_string(&name).unwrap();
        let read = Kind::read(&name);
        prop_assert_eq!(serde_json::from_str::<Kind>(&json).ok(), read.clone());
        if let Some(kind) = read {
            prop_assert_eq!((kind.name(), serde_json::to_string(&kind).unwrap()), (name.as_str(), json));
            prop_assert!(name.matches('/').count() == 1 && !name.contains(|c: char| c.is_uppercase() || c.is_whitespace()));
        }
    }

    /// Long files and pages in any order. Each is found again, whole and in its place, and one that lost or grew a byte isn't.
    #[test]
    fn pieces_make_exactly_what_was_cut(all in vec(proptest::option::of(ENTRY + 1..6 * PIECE), 1..6), at: prop::sample::Index, change in 0..5u8) {
        let cut: Vec<Vec<File>> = all.iter().map(|long| long.map_or_else(|| vec![file("image/webp", 9)], film)).collect();
        let mut files = cut.concat();
        let found = things(&files).unwrap();
        prop_assert_eq!(found, cut.iter().map(Vec::as_slice).collect::<Vec<_>>());
        for (long, one) in all.iter().zip(&cut) {
            prop_assert_eq!(long.unwrap_or(9), one.iter().map(|p| p.bytes).sum::<u64>());
        }
        let n = at.index(files.len());
        prop_assume!(files[n].kind.picture().is_none());
        match change {
            0 => files[n].bytes += 1,
            1 => files[n].bytes -= 1,
            2 => files[n].kind = Kind::read("video/webm").unwrap(),
            3 if files[n].whole.is_none() => files[n].whole = Some(Whole { print: Print::of(b"film"), bytes: ENTRY + 1 }),
            _ if files[n].whole.is_some() => files[n].whole.as_mut().unwrap().bytes += PIECE,
            _ => files.truncate(n), // so its last pieces never came
        }
        prop_assert_eq!(things(&files), None);
    }
}

/// Somebody signed this when a list could only hold pictures. Written again it has to come out the same, to the byte, or its
/// name would change and every seal there is would stop counting.
#[test]
fn what_was_signed_before_there_were_kinds_is_the_same() {
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let page = File { wide: Some(800), tall: Some(1200), alt: Some("A ferry".into()), ..file("image/webp", 1234) };
    let files = vec![page, file("image/jpeg", 9), file("image/avif", 9), file("image/png", 9)];
    let (by, title) = (key.public(), "Low Tide".into());
    let one =
        Release { by, title, number: 1, replaces: None, note: None, was: None, docks: vec![], files, about: None };
    let print = Print::of(&list::seal(&one, &key).unwrap());
    assert_eq!(print.to_string(), "9f2dc486feb0e44bc97f31643585a29b6fe79b218f64556172982a665d7903ac");
}
#[test]
fn only_a_long_file_that_isnt_a_picture_is_cut() {
    let cut = |kind: &str, bytes| {
        let mut all = film(bytes);
        all.iter_mut().for_each(|p| p.kind = Kind::read(kind).unwrap());
        things(&all).is_some()
    };
    assert!(cut("video/mp4", ENTRY + 1) && cut("video/mp4", 5 * PIECE) && !cut("video/mp4", ENTRY));
    assert!(!cut("image/webp", ENTRY + 1) && cut("image/jxl", ENTRY + 1));
    let huge = Some(Whole { print: Print::of(b"film"), bytes: u64::MAX });
    assert_eq!(things(&[File { whole: huge, ..file("video/mp4", PIECE) }]), None);
}
#[test]
fn a_kind_we_cant_open_never_gets_a_name_that_opens() {
    for (name, ending) in
        [("image/jpeg", "jpg"), ("application/x-sh", "bin"), ("text/html", "bin"), ("image/svg+xml", "bin")]
    {
        assert_eq!(Kind::read(name).unwrap().ending(), ending);
    }
    for picture in Picture::ALL {
        assert_eq!(Kind::from(picture).picture(), Some(picture));
    }
    let long = |n: usize| Kind::read(&format!("a/{}", "b".repeat(n - 2))).is_some();
    assert!(long(100) && !long(101));
}

#[test]
fn places_count_whole_files_and_keep_old_page_numbers() {
    use ferry_core::Place;
    let mut files = film(ENTRY + 1);
    files.push(file("image/jpeg", 10));
    let page = Place::read("2").unwrap();
    assert_eq!(page.write().as_deref(), Some("2"));
    assert_eq!(page.target(&files).unwrap(), &files[5..]);
    assert_eq!(Place::read(r#"{"file":1,"seconds":0}"#).unwrap().target(&files).unwrap(), &files[..5]);
    assert!(Place::read("3").unwrap().target(&files).is_none());
    assert!(Place::read(r#"{"file":2,"seconds":1}"#).unwrap().target(&files).is_none());
    for raw in [r#"{"file":1,"page":3}"#, r#"{"file":2,"seconds":30}"#] {
        assert_eq!(Place::read(raw).unwrap().write().as_deref(), Some(raw));
    }
}

#[test]
fn words_find_the_nearest_place_when_text_moves() {
    let raw = r#"{"file":1,"part":"Text/一.xhtml","characters":3,"words":"船出"}"#;
    let place = ferry_core::Place::read(raw).unwrap();
    assert_eq!(place.write().as_deref(), Some(raw));
    assert_eq!(place.find("🦀と、船出"), Some(3));
    assert_eq!(place.find("船出と、船出"), Some(4));
    assert_eq!(place.find("船出と海と空船出"), Some(0));
    assert_eq!(place.find("岸"), None);
}

#[test]
fn a_private_passage_requires_its_original_offset_or_one_selected_revision() {
    let place = ferry_core::Place::read(r#"{"file":2,"part":"Text/一.xhtml","characters":3,"words":"船出"}"#).unwrap();
    let (saved, revised, other) = (Print::of(b"old"), Print::of(b"revised"), Print::of(b"other"));
    let find = |selected, release, text| place.passage(saved, selected, release, 2, "Text/一.xhtml", text);
    // A crab, an e and a combining accent are three scalar values.
    assert_eq!(find(None, saved, "🦀e\u{301}船出、船出"), Some(3));
    assert_eq!(find(Some(revised), saved, "🦀e\u{301}船出、船出"), Some(3));
    assert_eq!(find(None, saved, "🦀é船出"), None);
    assert_eq!(find(Some(saved), saved, "🦀é船出"), None);
    assert_eq!(find(None, revised, "🦀e\u{301}船出"), None);
    assert_eq!(find(Some(revised), other, "🦀é船出"), None);
    assert_eq!(find(Some(revised), revised, "🦀é船出"), Some(2));
    assert_eq!(find(Some(revised), revised, "🦀e\u{301}船出、船出"), None);
    assert_eq!(find(Some(revised), revised, "岸"), None);
    for release in [saved, revised] {
        assert_eq!(place.passage(saved, Some(revised), release, 1, "Text/一.xhtml", "abc船出"), None);
        assert_eq!(place.passage(saved, Some(revised), release, 2, "text/一.xhtml", "abc船出"), None);
    }
}

#[test]
fn overlapping_quotations_are_ambiguous_only_for_private_relocation() {
    let saved = Print::of(b"old");
    let next = Print::of(b"new");
    let place = ferry_core::Place::read(r#"{"file":1,"part":"p","characters":1,"words":"船船"}"#).unwrap();
    assert_eq!(place.passage(saved, None, saved, 1, "p", "船船船"), Some(1));
    assert_eq!(place.passage(saved, Some(next), next, 1, "p", "船船船"), None);
    assert_eq!(place.find("船船船"), Some(1));
    assert_eq!(place.find("船船船船"), Some(1));
    let picture = ferry_core::Place::read("1").unwrap();
    assert_eq!(picture.passage(saved, None, saved, 1, "p", "船船船"), None);
}

#[test]
fn a_place_has_only_one_meaning_and_fits_a_fact() {
    for bad in [
        "0",
        "-1",
        "5001",
        "[1,null,null,null,null,null]",
        "{}",
        r#"{"file":0}"#,
        r#"{"file":1,"page":0}"#,
        r#"{"file":1,"seconds":0.5}"#,
        r#"{"file":1,"page":2,"seconds":0}"#,
        r#"{"file":1,"part":"a","characters":0}"#,
        r#"{"file":1,"words":"hello"}"#,
        r#"{"file":1,"part":"../a","characters":0,"words":"hello"}"#,
        r#"{"file":1,"part":"a","characters":0,"words":""}"#,
        r#"{"file":1,"part":"a","characters":0,"words":"hello","seconds":0}"#,
        &format!(r#"{{"file":1,"part":"a","characters":0,"words":"{}"}}"#, "x".repeat(500)),
    ] {
        assert!(ferry_core::Place::read(bad).is_none(), "{bad}");
    }
}
