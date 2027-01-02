//! Who may ask for what, and what they hear if they may not.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::{
    Fault, Print, SecretKey,
    http::{self, Caller, Heard, Refusal, Thing},
};
use proptest::prelude::*;

#[test]
fn requests_are_read_exactly() {
    let (print, key) = (Print::of(b"a"), SecretKey::from_bytes([[7; 32]; 2]).public());
    for thing in [
        Thing::Home,
        Thing::Part(http::PARTS[0]),
        Thing::Part(http::PARTS[4]),
        Thing::Newest(key),
        Thing::Who,
        Thing::Line(None),
        Thing::Line(Some(print)),
        Thing::Pair(print),
        Thing::Meet(print),
        Thing::Met(print),
        Thing::State,
        Thing::Works,
        Thing::Places,
        Thing::Work(print),
        Thing::File(print),
        Thing::Have(print),
        Thing::Verified(print),
        Thing::Talk(None),
        Thing::Talk(Some(print)),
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
    // Only three things can be given: a note, where you are, and a community's talk. `may` says who by.
    for (path, fits) in [
        (Thing::Places, true),
        (Thing::Newest(key), true),
        (Thing::Talk(None), true),
        (Thing::Talk(Some(print)), true),
        (Thing::Works, false),
        (Thing::Home, false),
        (Thing::File(print), false),
    ] {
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
fn nobody_gets_anything_before_we_know_who_they_are() {
    let (print, key) = (Print::of(b"a"), SecretKey::from_bytes([[7; 32]; 2]).public());
    // The match is only here so a new thing can't be added without a place in this law.
    let owner_only = |thing: Thing| match thing {
        Thing::State | Thing::Works | Thing::Places | Thing::Work(_) => true,
        Thing::Home | Thing::Part(_) | Thing::Who | Thing::Line(_) | Thing::Newest(_) => false,
        Thing::File(_) | Thing::Have(_) | Thing::Verified(_) | Thing::Pair(_) => false,
        Thing::Meet(_) | Thing::Met(_) | Thing::Talk(_) => false,
    };
    let all = [
        Thing::Home,
        Thing::Part(http::PARTS[0]),
        Thing::Who,
        Thing::Line(None),
        Thing::Line(Some(print)),
        Thing::Newest(key),
        Thing::State,
        Thing::Works,
        Thing::Places,
        Thing::Work(print),
        Thing::File(print),
        Thing::Have(print),
        Thing::Verified(print),
        Thing::Pair(print),
        Thing::Meet(print),
        Thing::Met(print),
        Thing::Talk(None),
        Thing::Talk(Some(print)),
    ];
    for thing in all {
        for method in ["GET", "HEAD", "PUT"] {
            let long = if method == "PUT" { "content-length: 5\r\n" } else { "" };
            let head = format!("{method} {} HTTP/1.1\r\nhost: 10.0.0.2:7077\r\n{long}\r\n", thing.path());
            let Ok(asked) = http::request(head.as_bytes(), None, false) else {
                assert!(method == "PUT", "{head}");
                continue;
            };
            let may = |caller| asked.may(caller).is_some();
            // A member has the proof of who they're talking to, and the talk. Nothing else here is ever theirs, and
            // nobody else has the talk, whoever they are.
            let talk = matches!(thing, Thing::Talk(_));
            assert_eq!(may(Caller::Member), talk || matches!(thing, Thing::Line(_)), "{head}");
            if talk {
                for caller in [Caller::Mine, Caller::Guest, Caller::Owner, Caller::Pairing, Caller::Stranger] {
                    assert!(!may(caller), "{head}");
                }
                continue;
            }
            if matches!(thing, Thing::Meet(_) | Thing::Met(_)) {
                for caller in [Caller::Mine, Caller::Guest, Caller::Owner, Caller::Pairing, Caller::Stranger] {
                    assert!(!may(caller), "{head}");
                }
                continue;
            }
            if matches!(thing, Thing::Verified(_)) {
                for caller in [Caller::Mine, Caller::Guest, Caller::Owner, Caller::Pairing, Caller::Stranger] {
                    assert_eq!(may(caller), caller == Caller::Mine && method == "GET");
                }
                continue;
            }
            let (line, pair) = (matches!(thing, Thing::Line(_)), matches!(thing, Thing::Pair(_)));
            assert!(!may(Caller::Stranger), "{head}");
            assert_eq!(may(Caller::Pairing), line || pair, "{head}");
            // Only your own devices give notes, and only you say where you are.
            let gives = method == "PUT";
            assert_eq!(may(Caller::Guest), !gives && !pair && !owner_only(thing), "{head}");
            assert_eq!(may(Caller::Mine), !pair && !owner_only(thing), "{head}");
            assert_eq!(may(Caller::Owner), !pair && (!gives || owner_only(thing)), "{head}");
        }
    }
}
#[test]
fn only_you_and_your_devices_see_what_you_keep_private() {
    let all = [Caller::Stranger, Caller::Pairing, Caller::Member, Caller::Guest, Caller::Mine, Caller::Owner];
    for (site, sees) in [("", vec![Caller::Mine, Caller::Owner]), ("origin: https://a.example\r\n", vec![Caller::Mine])]
    {
        let head = format!("GET / HTTP/1.1\r\nhost: localhost\r\n{site}\r\n");
        let asked = http::request(head.as_bytes(), None, true).unwrap();
        assert_eq!(all.into_iter().filter(|who| asked.sees_all(*who)).collect::<Vec<_>>(), sees, "{site}");
    }
}

proptest! {
    /// Whatever they send, good or bad, and whatever is or isn't here.
    #[test]
    fn a_stranger_hears_the_same_whatever_they_ask(
        raw in prop_oneof![
            proptest::collection::vec(any::<u8>(), 0..200),
            ("(GET|HEAD|PUT|POST|[A-Z]{1,8})", "/(who|line|works|state|talk|(f|have|work|pair|line|meet|met|talk)/[0-9a-f]{64}|[ -~]{0,40})",
             "(host: (localhost|10.0.0.2:7077|evil.example)\r\n)?", "(content-length: [0-9]{1,5}\r\n)?")
                .prop_map(|(method, path, host, long)| format!("{method} {path} HTTP/1.1\r\n{host}{long}\r\n").into_bytes()),
        ],
        near in any::<bool>(),
    ) {
        let said = http::admit(http::request(&raw, None, near), Caller::Stranger);
        prop_assert_eq!(said, Err(Refusal::NotHere));
        // Anybody we know is told what was wrong with it.
        prop_assert_eq!(http::admit(http::request(&raw, None, near), Caller::Guest), http::request(&raw, None, near));
    }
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
        let first = all.next().map(String::from);
        assert!(all.next().is_none(), "duplicate allow-origin header");
        first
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
        assert_eq!(from("https://reader.example", thing).may(Caller::Owner), None);
        assert_eq!(from("null", thing).may(Caller::Owner), None);
        assert_eq!(from("http://localhost:7077", thing).may(Caller::Owner), Some(thing), "our own page");
        assert_eq!(from("http://localhost:7077", thing).may(Caller::Guest), None);
    }
    assert_eq!(from("https://anybody.example", page).may(Caller::Guest), Some(page));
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
fn compact_push_requires_the_exact_advertisement() {
    let head = |value: &str| format!("HTTP/1.1 200 OK\r\n{value}\r\n\r\n");
    assert!(http::compact_push(head("Ferry-Push: cbor-2").as_bytes()));
    for wrong in ["", "ferry-push: cbor-20", "other: ferry-push: cbor-2", "ferry-push: json"] {
        assert!(!http::compact_push(head(wrong).as_bytes()));
    }
}

#[test]
fn only_our_private_history_replies_advertise_compact_pushes() {
    let thing = Thing::File(Print::of(b"piece"));
    let ask = http::ask(thing, "localhost", 0);
    let request = http::request(ask.as_bytes(), None, false).unwrap();
    for caller in [Caller::Mine, Caller::Pairing, Caller::Member, Caller::Guest, Caller::Owner] {
        let (head, _) = http::device_reply(&request, thing, caller, 12);
        assert_eq!(http::compact_push(head.as_bytes()), caller == Caller::Mine);
        assert_eq!(http::answer(head.as_bytes(), 0, 12).unwrap(), Heard::Here(0, 12));
    }
    let (head, _) = http::reply(&request, thing, "application/octet-stream", 12, &[]);
    assert!(!http::compact_push(head.as_bytes()));
}

#[test]
fn saying_nobody_is_waiting_only_ever_gets_you_less() {
    let print = Print::of(b"page");
    let read = |words: &str| http::request(words.as_bytes(), None, false).unwrap();
    for from in [0, 7] {
        let (plain, idle) =
            (http::ask(Thing::File(print), "here", from), http::ask_idly(Thing::File(print), "here", from));
        let (plain, idle) = (read(&plain.replace("here", "localhost")), read(&idle.replace("here", "localhost")));
        assert!(!plain.idle && idle.idle, "a ferry that says nothing is asking for somebody");
        assert_eq!(http::Request { idle: false, ..idle.clone() }, plain, "nothing else about it changes");
        for caller in [Caller::Stranger, Caller::Pairing, Caller::Member, Caller::Guest, Caller::Mine, Caller::Owner] {
            assert_eq!(idle.may(caller), plain.may(caller));
            assert_eq!(idle.sees_all(caller), plain.sees_all(caller));
        }
    }
    // It isn't busy and it isn't missing, and an older ferry, which only knows the number, takes it for busy.
    let later = Refusal::Later.reply();
    assert!(later.starts_with("HTTP/1.1 503 "));
    assert_eq!(http::answer(later.as_bytes(), 0, 100), Ok(Heard::Later));
    assert_eq!(http::answer(Refusal::Busy.reply().as_bytes(), 0, 100), Ok(Heard::Full));
}
