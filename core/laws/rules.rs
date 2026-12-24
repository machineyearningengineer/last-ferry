//! What has to be true of every name, key, picture, request and copy.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::unwrap_used
)] // a crash in a test is a failed test
use ferry_core::{
    Fault, Picture, Print, SecretKey,
    format::{Item, Latest, Library, Release},
    http::{self, Heard, Refusal, Thing, welcome},
    list, name,
    picture::look,
    verdict::{Verdict, fits, follows, judge, next_number},
};
use proptest::{collection::vec, prelude::*};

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
        let page = ferry_core::format::File { print: Print::of(b"a"), picture: Picture::Webp, bytes: 1, wide: Some(3), tall: None, alt: None };
        let release = Release { by: key.public(), title, number, docks: vec![], files: vec![page], about: None };
        let raw = list::seal(&release, &key).unwrap();
        prop_assert_eq!(list::open::<Release>(&raw, key.public()).unwrap(), release.clone());
        prop_assert_eq!(list::open_claimed::<Release>(&raw).unwrap(), release.clone());
        prop_assert_eq!(list::open::<Release>(&raw, SecretKey::from_bytes(other).public()), Err(Fault::NotSigned));
        prop_assert_eq!(list::seal(&release, &SecretKey::from_bytes(other)), Err(Fault::BadList));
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

#[test]
fn every_list_can_be_signed_and_a_huge_one_cant() {
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let (by, release) = (key.public(), Print::of(b"a"));
    let item = Item { from: by, release, title: None, series: None, label: None, date: None, docks: None };
    let library = Library { by, name: "Shelf".into(), number: 1, items: vec![item], parts: None };
    assert_eq!(list::open::<Library>(&list::seal(&library, &key).unwrap(), by), Ok(library));
    let latest = Latest { by, number: 1, list: release };
    let mut raw = list::seal(&latest, &key).unwrap();
    raw.resize(8192, b' ');
    assert_eq!(list::open::<Latest>(&raw, by), Ok(latest));
    raw.push(b' ');
    assert_eq!(list::open::<Latest>(&raw, by), Err(Fault::TooBig));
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
    // Whoever comes from this computer is taken for the owner, so a name somebody else can point here isn't enough.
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
fn requests_are_read_exactly() {
    let (print, key) = (Print::of(b"a"), SecretKey::from_bytes([[7; 32]; 2]).public());
    for thing in [
        Thing::Home,
        Thing::Part(http::PARTS[0]),
        Thing::Part(http::PARTS[4]),
        Thing::Newest(key),
        Thing::Who,
        Thing::Line,
        Thing::State,
        Thing::Works,
        Thing::Places,
        Thing::Work(print),
        Thing::File(print),
        Thing::Have(print),
    ] {
        for from in [0, 7] {
            let asked = http::request(http::ask(thing, "localhost", from).as_bytes(), None, true).unwrap();
            assert_eq!((asked.thing, asked.from, asked.stay), (Some(thing), from, true));
        }
    }
    let get = |line: &str, rest: &str| http::request(format!("{line}\r\n{rest}\r\n").as_bytes(), None, true);
    assert_eq!(get("GET /../../etc/passwd HTTP/1.1", "host: localhost\r\n").unwrap().thing, None);
    let more = get("GET /works?x=1&after=ab12 HTTP/1.1", "host: localhost\r\n").unwrap();
    assert_eq!((more.thing, more.after.as_str()), (Some(Thing::Works), "ab12"));
    assert_eq!(get("GET / HTTP/1.1", "host: evil.example\r\n"), Err(Refusal::WrongName));
    assert_eq!(get("GET / HTTP/1.1", ""), Err(Refusal::WrongName));
    assert_eq!(get("POST / HTTP/1.1", "host: localhost\r\n"), Err(Refusal::OnlyReading));
    assert_eq!(get("GET / HTTP/1.1", "host: localhost\r\ncontent-length: 5\r\n"), Err(Refusal::OnlyReading));
    assert_eq!(get("GET /", "host: localhost\r\n"), Err(Refusal::Nonsense));
    // Only two things can be given: a note, and where you are. `may` says who by.
    for (path, fits) in [(Thing::Places, true), (Thing::Newest(key), true), (Thing::Works, false), (Thing::Home, false)]
    {
        let given = get(&format!("PUT {} HTTP/1.1", path.path()), "host: localhost\r\ncontent-length: 5\r\n");
        assert_eq!(given.map(|asked| asked.gives), if fits { Ok(Some(5)) } else { Err(Refusal::OnlyReading) });
    }

    assert!(get("HEAD / HTTP/1.1", "host: localhost\r\n").unwrap().only_head && http::HEAD == 8192);
    let plain = get("GET / HTTP/1.1", "host: localhost\r\n").unwrap();
    assert!(!plain.only_head);
    // Only our own page may run anything, and only things named after their bytes are kept for ever.
    for (thing, runs, kept) in
        [(Thing::Home, true, false), (Thing::Part("/ferry.js"), false, false), (Thing::File(print), false, true)]
    {
        let (head, _) = http::reply(&plain, thing, "x", 1, &[]);
        assert_eq!(
            (head.contains("script-src 'self'"), head.contains("sandbox"), head.contains("immutable")),
            (runs, !runs, kept)
        );
    }

    let mut asked = get("GET / HTTP/1.0", "host: localhost\r\nrange: bytes=10-\r\n").unwrap();
    assert!(!asked.stay);
    let (head, from) = http::reply(&asked, Thing::File(print), "image/webp", 100, &[]);
    assert!(from == 10 && head.contains("content-range: bytes 10-99/100\r\n") && head.ends_with("\r\n\r\n"));
    assert_eq!(http::answer(head.as_bytes(), 10, 99), Err(Fault::TooBig));
    assert_eq!(http::answer(head.as_bytes(), 10, 100), Ok(Heard::Here(10, 90)));
    assert_eq!(http::answer(head.as_bytes(), 9, 100), Err(Fault::Damaged), "it answered something else");
    asked.from = 100;
    let (head, from) = http::reply(&asked, Thing::File(print), "image/webp", 100, &[]);
    assert_eq!((from, http::answer(head.as_bytes(), 100, 100)), (0, Ok(Heard::Here(0, 100))));
    assert_eq!(http::answer(Refusal::NotHere.reply().as_bytes(), 0, 100), Ok(Heard::Missing));
    assert_eq!(http::answer(Refusal::Busy.reply().as_bytes(), 0, 100), Ok(Heard::Full));
}

#[test]
fn a_website_reads_only_what_it_was_let_read() {
    let page = Thing::File(Print::of(b"a"));
    let owns = [Thing::State, Thing::Works, Thing::Places, Thing::Work(Print::of(b"a"))];
    let from = |site: &str, thing: Thing| {
        let head = format!("GET {} HTTP/1.1\r\nhost: localhost:7077\r\norigin: {site}\r\n\r\n", thing.path());
        http::request(head.as_bytes(), None, true).unwrap()
    };
    let let_in = ["https://reader.example".to_string()];
    let named = |site: &str, let_in: &[String]| {
        let (head, _) = http::reply(&from(site, page), page, "x", 1, let_in);
        assert!(head.contains("\r\nvary: origin\r\n"), "one site's answer could be kept and given to another");
        let mut all = head.split("\r\n").filter_map(|l| l.strip_prefix("access-control-allow-origin: "));
        (all.next().map(String::from), all.next()).0
    };
    assert_eq!(named("https://reader.example", &let_in).as_deref(), Some("https://reader.example"));
    assert_eq!(named("https://reader.example", &[]), None, "nobody is let in to start with");
    for other in
        ["https://reader.example.evil.example", "http://reader.example", "https://reader.example:8443", "null", "*"]
    {
        assert_eq!(named(other, &let_in), None, "{other}");
    }
    // The owner's own screens stay the owner's, even from a site they let in, open on their own computer.
    for thing in owns {
        assert_eq!(from("https://reader.example", thing).may(true), None);
        assert_eq!(from("null", thing).may(true), None);
        assert_eq!(from("http://localhost:7077", thing).may(true), Some(thing), "our own page");
        assert_eq!(from("http://localhost:7077", thing).may(false), None);
    }
    assert_eq!(from("https://anybody.example", page).may(false), Some(page));
    // A website can't tell what's here from the way it's refused.
    let (found, _) = http::reply(&from("https://other.example", page), page, "x", 1, &let_in);
    for said in [found, Refusal::NotHere.reply(), Refusal::Busy.reply()] {
        assert!(said.contains("\r\ncross-origin-resource-policy: same-origin\r\nvary: origin\r\n"), "{said}");
    }
}

#[test]
fn a_private_door_only_opens_with_its_pass() {
    let page = Thing::File(Print::of(b"a"));
    let through = |path: &str| {
        http::request(format!("GET {path} HTTP/1.1\r\nhost: 127.0.0.1\r\n\r\n").as_bytes(), Some("abc"), true)
    };
    assert_eq!(through(&format!("/abc{}", page.path())).unwrap().thing, Some(page));
    for wrong in [page.path(), "/works".into(), "/abc".into(), "/abcworks".into(), format!("/abd{}", page.path())] {
        assert_eq!(through(&wrong).unwrap().thing, None, "{wrong}");
    }
}

#[test]
fn an_old_notice_and_a_stolen_key_are_noticed() {
    let by = SecretKey::from_bytes([[1; 32]; 2]).public();
    let with = |lock, number, page: &[u8]| (lock, Latest { by, number, list: Print::of(page) });
    let seen = with(1, 3, b"a");
    assert_eq!(follows(None, &seen), Ok(()));
    assert_eq!(follows(Some(&seen), &seen), Ok(()), "the same one again is fine");
    assert_eq!(follows(Some(&seen), &with(1, 4, b"b")), Ok(()));
    assert_eq!(follows(Some(&seen), &with(1, 3, b"b")), Err(Fault::TwoVersions));
    assert_eq!(follows(Some(&seen), &with(1, 2, b"a")), Err(Fault::Older));
    // A thief signs the highest number there is. It counts for nothing once the key is replaced.
    assert_eq!(follows(Some(&seen), &with(0, u64::MAX, b"b")), Err(Fault::OldKey));
    assert_eq!(follows(Some(&with(0, u64::MAX, b"b")), &seen), Ok(()));
}
