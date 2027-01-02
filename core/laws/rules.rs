//! What has to be true of every name, key, picture and copy.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::unwrap_used
)] // a crash in a test is a failed test
use ferry_core::{
    Fault, Picture, Print, PublicKey, SecretKey,
    format::{File, Item, Latest, Library, Release},
    http::{self, welcome},
    list, name,
    picture::look,
    verdict::{Verdict, fits, follows, judge, line, next_number},
};
use proptest::{collection::vec, prelude::*};
use serde::{Deserialize, Serialize};

mod fixture;
use fixture::file;

proptest! {
    #[test]
    fn a_strangers_name_cant_go_anywhere(stranger in "\\PC{0,200}|[./\\\\ a-zé]{0,300}|(con|nul|com1)[. a]{0,4}") {
        let safe = name::clean(&stranger);
        prop_assert!(!safe.is_empty() && safe.len() <= name::LONGEST);
        prop_assert!(!safe.contains(['/', '\\', ':', '\0']) && !safe.starts_with('.') && !safe.ends_with(['.', ' ']));
        prop_assert_eq!(name::clean(&safe), safe.clone(), "cleaning twice changed it");
    }

    #[test]
    fn a_copy_never_eats_the_space_left_alone(need: u64, keep: u64, free: u64, last: u64, clock: u64) {
        prop_assert_eq!(fits(need, keep, free), u128::from(need) + u128::from(keep) <= u128::from(free));
        prop_assert!(fits(need / 2, keep / 2, need / 2 + keep / 2) && !fits(need / 2 + 1, keep / 2, need / 2 + keep / 2));
        prop_assert_eq!(next_number(last, clock), if last >= clock { last.saturating_add(1) } else { clock });
    }

    #[test]
    fn a_signed_list_comes_back_the_same_and_only_from_its_key(a: [u8; 32], b: [u8; 32], title: String, number: u64) {
        prop_assume!(a != b);
        let (secret, other) = ([a, b], [a, a]);
        let key = SecretKey::from_bytes(secret);
        let page = File { wide: Some(3), ..file("image/webp", 1) };
        let release = Release { by: key.public(), title, number, replaces: None, note: None, was: None, docks: vec![], files: vec![page], about: None };
        let raw = list::seal(&release, &key).unwrap();
        prop_assert_eq!(list::open::<Release>(&raw, key.public()).unwrap(), release.clone());
        prop_assert_eq!(list::open_claimed::<Release>(&raw).unwrap(), release.clone());
        prop_assert_eq!(list::open::<Release>(&raw, SecretKey::from_bytes(other).public()), Err(Fault::NotSigned));
        prop_assert_eq!(list::seal(&release, &SecretKey::from_bytes(other)), Err(Fault::BadList));
    }

    /// Whatever anybody signs, only the same key's releases can take a release's place. Everybody who has the same ones picks
    /// the same one, in whatever order they came, and one they never got makes no difference to the rest. A loop, a fork and
    /// a very long line are only more of the same.
    #[test]
    fn only_your_own_fix_takes_your_place(
        all in vec((0..2u8, 0..5u64, proptest::option::of(0..6u8)), 1..12), turn in any::<prop::sample::Index>(), lost in any::<prop::sample::Index>()
    ) {
        let keys = [1, 2].map(|n| SecretKey::from_bytes([[n; 32]; 2]).public());
        let all: Vec<(Release, Print)> = all.iter().enumerate().map(|(n, (by, number, to))| {
            let replaces = to.map(|to| Print::of(&[to]));
            let title = n.to_string();
            (Release { by: keys[usize::from(*by)], title, number: *number, replaces, note: None, was: None, docks: vec![], files: vec![], about: None }, Print::of(&[n as u8]))
        }).collect();
        let newest = |all: &[(Release, Print)], of: &(Release, Print)| {
            let mine = all.iter().filter(|r| line(&r.0, r.1).0 == line(&of.0, of.1).0);
            mine.max_by_key(|r| line(&r.0, r.1).1).cloned().unwrap()
        };
        let mut other = all.clone();
        other.rotate_left(turn.index(all.len()));
        let gone = other.remove(lost.index(all.len()));
        for one in &all {
            let now = newest(&all, one);
            prop_assert_eq!(now.0.by, one.0.by, "somebody else took its place");
            prop_assert!(now.0.number >= one.0.number);
            prop_assert_eq!(newest(&all, &now), now.clone(), "it goes round for ever");
            if one != &gone && now != gone {
                prop_assert_eq!(newest(&other, one), now);
            }
        }
    }

    #[test]
    fn no_bytes_crash_the_picture_or_request_reader(b: Vec<u8>, start in 0..5usize) {
        let first: [&[u8]; 5] = [b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff", b"RIFF\0\0\0\0WEBPVP8X", b"\0\0\0\0ftypavif", b"GET / HTTP/1.1\r\nhost: "];
        let all = [first[start], &b].concat();
        if let Ok((_, size)) = look(&all) {
            prop_assert!(u64::from(size.wide) * u64::from(size.tall) <= ferry_core::picture::PIXELS);
        }
        let _ = (http::request(&all, None, true), http::answer(&all, 0, 10), http::end(&all, start));
    }

    /// Bytes can arrive in any pieces. The end is found in the same place.
    #[test]
    fn the_end_of_a_request_is_found_in_pieces(before in "[a\r\n]{0,40}", cuts in vec(1..9usize, 1..60)) {
        let all = [before.as_bytes(), b"\r\n\r\n", b"rest"].concat();
        let whole = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let (mut seen, mut found) = (0, None);
        for cut in cuts.into_iter().chain([100]) {
            let now = (seen + cut).min(all.len());
            found = found.or(http::end(&all[..now], seen));
            seen = now;
        }
        prop_assert_eq!(found, Some(whole));
    }

    #[test]
    fn a_copy_names_exactly_what_was_lost(before in vec(0..40u8, 0..30), lost in vec(any::<bool>(), 30)) {
        let before: Vec<Print> = before.iter().map(|b| Print::of(&[*b])).collect();
        let now: Vec<Print> = before.iter().zip(&lost).map(|(p, bad)| if *bad { Print::of(b"rot") } else { *p }).collect();
        match judge(false, &before, &now) {
            Verdict::Same => prop_assert_eq!(&before, &now),
            Verdict::Damaged(which) => {
                let real: Vec<usize> = (0..before.len()).filter(|i| !now.contains(&before[*i])).collect();
                prop_assert_eq!(which, real);
            }
            Verdict::Edited => prop_assert!(false, "nobody touched it"),
        }
        prop_assert_eq!(judge(true, &before, &now) == Verdict::Same, before == now);
    }
}

#[test]
fn names_are_cleaned_exactly() {
    let long = "x".repeat(200);
    for (name, safe) in [
        ("Low Tide", "Low Tide"),
        ("a/b  \u{202e}c", "a b c"),
        ("...", "Untitled"),
        ("con.txt", "_con.txt"),
        ("LPT9", "_LPT9"),
        ("comet", "comet"),
        (&long, &long[..120]),
        (&format!("{} é", "x".repeat(118)), &"x".repeat(118)),
    ] {
        assert_eq!(name::clean(name), safe);
    }
    // The last letter doesn't fit. A short word after it would, but the name has already been cut.
    let long = "x".repeat(name::LONGEST - 3);
    assert_eq!(name::clean(&format!("{long}😀 a")), long);
}

/// A release as Ferry knew it before there were fixes.
#[derive(Serialize, Deserialize)]
struct Before {
    by: PublicKey,
    title: String,
    number: u64,
    docks: Vec<String>,
    files: Vec<File>,
}
impl list::List for Before {
    const KIND: &'static str = "release";
    const MOST: u64 = 4 << 20;
    fn by(&self) -> PublicKey {
        self.by
    }
}
#[test]
fn an_older_reader_still_opens_a_fix() {
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let print = Print::of(b"a");
    let page = file("image/png", 1);
    let (note, docks) = (Some("Page 9".into()), vec![]);
    let (by, title, files) = (key.public(), "Low Tide".into(), vec![page]);
    let was = Some(Item { from: by, release: print, title: None, series: None, label: None, date: None, docks: None });
    let fix = Release { by, title, number: 2, replaces: Some(print), note, was, docks, files, about: None };
    let raw = list::seal(&fix, &key).unwrap();
    let old: Before = list::open(&raw, by).unwrap();
    assert_eq!((old.title, old.number, old.files), (fix.title.clone(), 2, fix.files.clone()));
    // And the other way round. One from before is signed exactly as it was, so its name doesn't change.
    let plain = Release { number: 1, replaces: None, note: None, was: None, ..fix };
    let old = Before { by, title: plain.title.clone(), number: 1, docks: vec![], files: plain.files.clone() };
    assert_eq!(list::seal(&plain, &key), list::seal(&old, &key));
}

#[test]
fn every_list_can_be_signed_and_a_huge_one_cant() {
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let (by, release) = (key.public(), Print::of(b"a"));
    let item = Item { from: by, release, title: None, series: None, label: None, date: None, docks: None };
    let library =
        Library { by, name: "Shelf".into(), number: 1, items: vec![item], parts: None, about: None, links: None };
    assert_eq!(list::open::<Library>(&list::seal(&library, &key).unwrap(), by), Ok(library));
    let latest = Latest { shelf: None, by, number: 1, list: release };
    let mut raw = list::seal(&latest, &key).unwrap();
    raw.resize(8192, b' ');
    assert_eq!(list::open::<Latest>(&raw, by), Ok(latest));
    raw.push(b' ');
    assert_eq!(list::open::<Latest>(&raw, by), Err(Fault::TooBig));
}

/// A Ferry from before profiles opens a shelf that has one, and a shelf without one is signed exactly as it was.
#[test]
fn a_profile_changes_nothing_for_a_reader_from_before() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Before {
        by: PublicKey,
        name: String,
        number: u64,
        items: Vec<Item>,
    }
    impl list::List for Before {
        const KIND: &'static str = "library";
        const MOST: u64 = Library::MOST;
        fn by(&self) -> PublicKey {
            self.by
        }
    }
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let (by, name, number, items) = (key.public(), "Tide Press".to_string(), 1, vec![]);
    let (about, links) = (Some("Two people and a riso printer".into()), Some(vec!["https://tide.example/".into()]));
    let told = Library { by, name: name.clone(), number, items: items.clone(), parts: None, about, links };
    let raw = list::seal(&told, &key).unwrap();
    let old = Before { by, name, number, items };
    assert_eq!(list::open::<Before>(&raw, by).as_ref(), Ok(&old));
    assert_eq!(list::open::<Library>(&raw, by).as_ref(), Ok(&told));
    assert_eq!(list::seal(&Library { about: None, links: None, ..told }, &key), list::seal(&old, &key));
}

/// Nobody signed a part by itself, so its print is all that makes it count.
#[test]
fn a_part_is_what_the_shelf_named() {
    let (from, release) = (SecretKey::from_bytes([[7; 32]; 2]).public(), Print::of(b"a"));
    let item = Item { from, release, title: None, series: None, label: None, date: None, docks: None };
    let mut raw = serde_json::to_vec(&[&item]).unwrap();
    assert_eq!(list::part(&raw, Print::of(&raw)), Ok(vec![item]));
    assert_eq!(list::part(&raw, release), Err(Fault::Changed));
    raw.resize(1 << 20, b' ');
    assert!(list::part(&raw, Print::of(&raw)).is_ok());
    raw.push(b' ');
    assert_eq!(list::part(&raw, Print::of(&raw)), Err(Fault::TooBig));
    assert_eq!(list::part(b"{}", Print::of(b"{}")), Err(Fault::BadList));
    assert_eq!(list::WHOLE, 64 << 20);
}

#[test]
fn everything_can_be_written_down() {
    let (print, by) = (Print::of(b"a"), SecretKey::from_bytes([[7; 32]; 2]).public());
    assert_eq!((format!("{print:?}"), format!("{by:?}")), (print.to_string(), by.to_string()));
    let text = print.to_string();
    for wrong in [&text[1..], &text[2..], &format!("{text}0"), &format!("{text}00"), &text.to_uppercase()] {
        assert_eq!(Print::read(wrong), None);
    }
    assert_eq!(Fault::Locked.to_string(), "locked with a password");
    let kinds = Picture::ALL.map(|p| (p.mime(), p.ending()));
    let real = [("image/avif", "avif"), ("image/webp", "webp"), ("image/png", "png"), ("image/jpeg", "jpg")];
    assert_eq!(kinds, real);
}

#[test]
fn every_kind_of_picture_says_how_big_it_is() {
    let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xc4\0\x09\x08\0\x01\0\x01ab\xff\xff\xc0\0\x0b\x08\x04\xb0\x03\x20";
    let png = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &800u32.to_be_bytes(), &1200u32.to_be_bytes()].concat();
    let webp = [&b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0"[..], &[0x1f, 3, 0], &[0xaf, 4, 0]].concat();
    // 16,383 across is every bit WebP has. The bits above it mean something else.
    let exact = [&b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f"[..], &(799u32 | 1199 << 14 | 1 << 28).to_le_bytes()].concat();
    let plain =
        [&b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0abc\x9d\x01\x2a"[..], &0x4320u16.to_le_bytes(), &0x44b0u16.to_le_bytes()]
            .concat();
    let ispe = [&b"ispe\0\0\0\0"[..], &800u32.to_be_bytes(), &1200u32.to_be_bytes()].concat();
    let avif = [&b"\0\0\0\x1cftypavif"[..], &[0; 40], &ispe].concat();
    for (b, kind) in [(&jpeg[..], Picture::Jpeg), (&png, Picture::Png), (&webp, Picture::Webp), (&avif, Picture::Avif)]
    {
        let (got, size) = look(b).unwrap();
        assert_eq!((got, size.wide, size.tall), (kind, 800, 1200));
    }
    for b in [&exact, &plain] {
        let (got, size) = look(b).unwrap();
        assert_eq!((got, size.wide, size.tall), (Picture::Webp, 800, 1200));
    }
    assert_eq!(Picture::of(b"RIFF\0\0\0\0WAVE"), None);
    let sized =
        |wide: u32, tall: u32| look(&[&png[..16], &wide.to_be_bytes(), &tall.to_be_bytes()].concat()).map(|p| p.1.wide);
    assert_eq!((sized(0, 5), sized(5, 0)), (Err(Fault::NotAPicture), Err(Fault::NotAPicture)));
    assert_eq!((sized(10_000, 10_000), sized(10_000, 10_001)), (Ok(10_000), Err(Fault::TooManyPixels)));
    let huge = [&png[..16], &100_000u32.to_be_bytes(), &100_000u32.to_be_bytes()].concat();
    assert_eq!(look(&huge), Err(Fault::TooManyPixels));
    assert_eq!(look(b"<svg><script>"), Err(Fault::NotAPicture));
    for real in ["page1.webp", "page2.webp", "page3.webp"] {
        let b = std::fs::read(format!("{}/../prototype/{real}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert_eq!(look(&b).unwrap().0, Picture::Webp);
    }
}

#[test]
fn only_plain_names_get_in() {
    for good in ["localhost:7077", "192.168.1.5:7077", "[::1]:7077", "kitchen.local"] {
        assert!(welcome(good, false), "{good}");
    }
    // The owner's page is on this computer, so a name somebody else can point here isn't enough.
    for (host, in_) in [
        ("localhost:7077", true),
        ("127.0.0.1", true),
        ("[::1]:7077", true),
        ("kitchen.local:7077", false),
        ("192.168.1.5", false),
    ] {
        assert_eq!(welcome(host, true), in_, "{host}");
    }
    for bad in ["evil.example", "evil.example:7077", "localhost.evil.example", "", "[evil]", "[::1"] {
        assert!(!welcome(bad, false) && !welcome(bad, true), "{bad}");
    }
}

#[test]
fn an_old_notice_and_a_stolen_key_are_noticed() {
    let by = SecretKey::from_bytes([[1; 32]; 2]).public();
    let with = |lock, number, page: &[u8]| (lock, Latest { shelf: None, by, number, list: Print::of(page) });
    let seen = with(1, 3, b"a");
    let mut scoped = seen.clone();
    scoped.1.shelf = Some(Print::of(b"one folder"));
    let raw = list::seal(&scoped.1, &SecretKey::from_bytes([[1; 32]; 2])).unwrap();
    assert_eq!(list::open::<Latest>(&raw, by), Ok(scoped.1.clone()));
    assert_eq!(follows(Some(&scoped), &scoped), Ok(()));
    assert_eq!(follows(None, &seen), Ok(()));
    assert_eq!(follows(Some(&seen), &seen), Ok(()), "the same one again is fine");
    assert_eq!(follows(Some(&seen), &with(1, 4, b"b")), Ok(()));
    assert_eq!(follows(Some(&seen), &with(1, 3, b"b")), Err(Fault::TwoVersions));
    assert_eq!(follows(Some(&seen), &with(1, 2, b"a")), Err(Fault::Older));
    // A thief signs the highest number there is. It counts for nothing once the key is replaced.
    assert_eq!(follows(Some(&seen), &with(0, u64::MAX, b"b")), Err(Fault::OldKey));
    assert_eq!(follows(Some(&with(0, u64::MAX, b"b")), &seen), Ok(()));
}

#[test]
fn reserved_names_keep_their_prefix_within_the_byte_limit() {
    for (end, kept) in [
        ("x".repeat(116), "x".repeat(115)),
        ("é".repeat(58), "é".repeat(57)),
        (format!("{} x", "x".repeat(114)), "x".repeat(114)),
        (format!("{}.x", "x".repeat(114)), "x".repeat(114)),
    ] {
        let safe = name::clean(&format!("CON.{end}"));
        assert_eq!(safe, format!("_CON.{kept}"));
        assert!(safe.len() <= name::LONGEST);
        assert_eq!(name::clean(&safe), safe);
    }
}
