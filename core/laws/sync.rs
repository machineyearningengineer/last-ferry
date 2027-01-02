//! What an app may say about your place, and how KOReader names a book and counts its pages.
use ferry_integrations::sync::{Ask, LOOKS, MOST, asked, counts, order};
use std::cmp::Ordering;

const KEY: &str = "900150983cd24fb0d6963f7d28e17f72";
const BOOK: &str = "5f84f6d5801ff4cca4c09aea4ab10c10";

fn say(first: &str, more: &str) -> Option<Ask> {
    let head =
        format!("{first} HTTP/1.1\r\nhost: 192.168.1.4:7077\r\nx-auth-user: ferry\r\nx-auth-key: {KEY}\r\n{more}\r\n");
    asked(head.as_bytes()).map(|asked| asked.ask)
}

#[test]
fn there_are_three_things_to_ask() {
    assert_eq!(say("GET /opds/users/auth", ""), Some(Ask::Known));
    assert_eq!(say(&format!("GET /opds/syncs/progress/{BOOK}"), ""), Some(Ask::Get { book: BOOK.into() }));
    assert_eq!(say("PUT /opds/syncs/progress", "content-length: 200\r\n"), Some(Ask::Put { size: 200 }));
}

#[test]
fn nothing_else_is_heard() {
    for (first, more) in [
        ("POST /opds/users/create", "content-length: 10\r\n"),
        ("GET /opds", ""),
        ("GET /opds/all", ""),
        ("GET /syncs/progress/5f84f6d5801ff4cca4c09aea4ab10c10", ""),
        ("GET /opds/syncs/progress/", ""),
        ("GET /opds/syncs/progress/5F84F6D5801FF4CCA4C09AEA4AB10C10", ""),
        ("GET /opds/syncs/progress/../../who", ""),
        ("DELETE /opds/syncs/progress", "content-length: 10\r\n"),
        ("PUT /opds/syncs/progress", ""),
        ("PUT /opds/syncs/progress", "content-length: 0\r\n"),
        ("PUT /opds/syncs/progress", "content-length: +9\r\n"),
        ("PUT /opds/syncs/progress", "content-length: 9\r\ncontent-length: 9\r\n"),
        ("PUT /opds/syncs/progress", "content-length: 9\r\ntransfer-encoding: chunked\r\n"),
        ("PUT /opds/syncs/progress", &format!("content-length: {}\r\n", MOST + 1)),
        ("GET /opds/users/auth", "content-length: 9\r\n"),
        ("GET /opds/users/auth", &format!("x-auth-key: {KEY}\r\n")),
    ] {
        assert_eq!(say(first, more), None, "{first} {more}");
    }
    assert!(asked(b"GET /opds/users/auth HTTP/1.1\r\nx-auth-user: ferry\r\n\r\n").is_none());
    assert!(asked(b"GET /opds/users/auth HTTP/1.1\r\nx-auth-key: secret\r\n\r\n").is_none());
}

#[test]
fn a_book_is_looked_at_where_koreader_looks() {
    // `bit.lshift(1024, 2 * i)` for i from -1 to 10. LuaJIT only counts shifts up to 31, so -2 is 30, which leaves 0.
    assert_eq!(LOOKS[..4], [0, 1024, 4096, 16384]);
    assert!(LOOKS[1..].windows(2).all(|two| two[1] == two[0] * 4));
    assert_eq!(LOOKS.last(), Some(&(1 << 30)));
}

#[test]
fn pages_go_in_the_order_koreader_shows_them() {
    // Seen in KOReader 2026.07.1, in a CBZ made to be awkward.
    let shown = ["a/1.png", "a/2.png", "a/10.png", "B/1.png", "b2/1.png", "c/Page 2.png", "c/page 10.png"];
    for (i, a) in shown.iter().enumerate() {
        for (j, b) in shown.iter().enumerate() {
            assert_eq!(order(a, b), i.cmp(&j), "{a} and {b}");
        }
    }
    assert_eq!(order("001.png", "1.PNG"), Ordering::Equal);
    assert_eq!(order("1", "1a"), Ordering::Less);
    assert_eq!(order("9", "a"), Ordering::Less);
    assert_eq!(order("", ""), Ordering::Equal);
    assert_eq!(order(&"9".repeat(99), &"9".repeat(98)), Ordering::Equal);
}

#[test]
fn order_never_contradicts_itself() {
    let all = ["", "0", "00", "1", "10", "2", "a", "A", "a1", "A01b", "a/1", "a1/", "é", "é1", "z", "_", "a 2", "a10"];
    for a in all {
        for b in all {
            assert_eq!(order(a, b), order(b, a).reverse());
            for c in all {
                if order(a, b).is_le() && order(b, c).is_le() {
                    assert!(order(a, c).is_le(), "{a} {b} {c}");
                }
            }
        }
    }
}

#[test]
fn only_pictures_count_as_pages() {
    assert!(counts("a/1.PNG") && counts("1.webp") && counts(".jpg"));
    assert!(!counts("ComicInfo.xml") && !counts("png") && !counts("1.jpg.txt") && !counts(""));
}
