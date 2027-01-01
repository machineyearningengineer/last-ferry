//! What Mihon may ask, in the words of a Komga server, and which of it each kind of key opens.
use ferry_integrations::komga::{Ask, Asked, Key, MOST, asked};

const PASSWORD: &str = "abcdefghjkmnpqrs";
const TOKEN: &str = "900150983cd24fb0d6963f7d28e17f72";

fn with(first: &str, lines: &str) -> Option<Asked> {
    asked(format!("{first} HTTP/1.1\r\nhost: 192.168.1.4:7077\r\n{lines}\r\n").as_bytes())
}
fn say(first: &str, more: &str) -> Option<Ask> {
    with(first, &format!("x-api-key: {PASSWORD}\r\n{more}")).map(|asked| asked.ask)
}
fn get(path: &str) -> Option<Ask> {
    say(&format!("GET {path}"), "")
}

#[test]
fn each_address_means_one_thing() {
    let (place, book) = (String::from("4c6f77"), "ab".repeat(32));
    assert_eq!(get("/opds/api/v1/libraries"), Some(Ask::Libraries));
    for words in ["genres", "tags", "publishers", "authors"] {
        assert_eq!(get(&format!("/opds/api/v1/{words}")), Some(Ask::NoWords));
    }
    assert_eq!(get("/opds/api/v1/collections?unpaged=true"), Some(Ask::NoRows));
    assert_eq!(get("/opds/api/v1/readlists?page=0&search="), Some(Ask::NoRows));
    assert_eq!(get("/opds/api/v1/series/4c6f77"), Some(Ask::Series { place: place.clone() }));
    assert_eq!(get("/opds/api/v1/series/4c6f77/thumbnail"), Some(Ask::Cover { place: place.clone() }));
    let chapters = "/opds/api/v1/series/4c6f77/books?unpaged=true&media_status=READY&deleted=false";
    assert_eq!(get(chapters), Some(Ask::Chapters { place: place.clone() }));
    assert_eq!(get(&format!("/opds/api/v1/books/{book}/pages")), Some(Ask::Pages { book: book.clone() }));
    assert_eq!(
        get(&format!("/opds/api/v1/books/{book}/pages/12?convert=png")),
        Some(Ask::Page { book: book.clone(), page: 12 })
    );
    let progress = "/opds/api/v2/series/4c6f77/read-progress/tachiyomi";
    assert_eq!(get(progress), Some(Ask::Progress { place: place.clone() }));
    assert_eq!(say(&format!("PUT {progress}"), "content-length: 30\r\n"), Some(Ask::Reached { place }));
}

#[test]
fn a_list_says_its_page_and_what_comes_first() {
    let list = |query: &str| say(&format!("POST /opds/api/v1/series/list{query}"), "content-length: 60\r\n");
    assert_eq!(list("?page=0&sort=metadata.titleSort%2Casc"), Some(Ask::List { page: 0, added: false }));
    assert_eq!(list("?page=3&sort=lastModifiedDate%2Cdesc"), Some(Ask::List { page: 3, added: true }));
    assert_eq!(list("?page=1&sort=createdDate,desc"), Some(Ask::List { page: 1, added: true }));
    assert_eq!(list("?page=0"), Some(Ask::List { page: 0, added: false }));
    assert_eq!(list(""), Some(Ask::List { page: 0, added: false }));
    for bad in ["?page=", "?page=-1", "?page=+1", "?page=x", "?page=4294967296"] {
        assert_eq!(list(bad), None, "{bad}");
    }
    assert_eq!(say("POST /opds/api/v1/books/list?page=0", "content-length: 60\r\n"), Some(Ask::NoRows));
}

#[test]
fn nothing_else_is_heard() {
    let book = "ab".repeat(32);
    for path in [
        "/api/v1/libraries",
        "/opds/api/v1",
        "/opds/api/v1/users/me",
        "/opds/api/v2/series/4c6f77",
        "/opds/api/v1/series",
        "/opds/api/v1/series/",
        "/opds/api/v1/series/4C",
        "/opds/api/v1/series/4c6",
        "/opds/api/v1/series/../../who",
        "/opds/api/v1/series/4c6f77/file",
        "/opds/api/v1/series/list",
        "/opds/api/v1/books/abcd/pages",
        &format!("/opds/api/v1/books/{book}"),
        &format!("/opds/api/v1/books/{book}/file"),
        &format!("/opds/api/v1/books/{book}/pages/0"),
        &format!("/opds/api/v1/books/{book}/pages/+1"),
        &format!("/opds/api/v1/books/{book}/pages/1/2"),
        "/state",
    ] {
        assert_eq!(get(path), None, "{path}");
    }
    let (list, progress) = ("POST /opds/api/v1/series/list", "PUT /opds/api/v2/series/4c6f77/read-progress/tachiyomi");
    for first in [list, progress] {
        for more in
            ["", "content-length: 0\r\n", "content-length: +9\r\n", "content-length: 9\r\ncontent-length: 9\r\n"]
        {
            assert_eq!(say(first, more), None, "{first} {more}");
        }
        assert_eq!(say(first, &format!("content-length: {}\r\n", MOST + 1)), None);
        assert_eq!(say(first, "content-length: 9\r\ntransfer-encoding: chunked\r\n"), None);
        assert_eq!(with(first, &format!("content-length: {MOST}\r\nx-api-key: a\r\n")).map(|a| a.size), Some(MOST));
    }
    for first in ["DELETE /opds/api/v1/series/4c6f77", "PUT /opds/api/v1/series/4c6f77", "HEAD /opds/api/v1/libraries"]
    {
        assert_eq!(say(first, "content-length: 9\r\n"), None, "{first}");
    }
    assert_eq!(
        say("GET /opds/api/v1/libraries", "content-length: 9\r\n"),
        None,
        "only a list or a place has more to say"
    );
}

#[test]
fn a_key_comes_once_or_not_at_all() {
    let key = |lines: &str| with("GET /opds/api/v1/libraries", lines).map(|asked| asked.key);
    assert_eq!(key("X-API-Key: abc\r\n"), Some(Key::Password("abc".into())));
    for bad in ["", "x-api-key:\r\n", "x-api-key: a\r\nx-api-key: b\r\n", "authorization: Basic YTpi\r\n"] {
        assert_eq!(key(bad), None, "{bad}");
    }
}

/// Mihon's tracker sends no key, only the cookie it was given. So that opens what the tracker needs and no more.
#[test]
fn a_cookie_opens_one_series_and_your_place_in_it() {
    let cookie = format!("cookie: theme=dark; ferry-place={TOKEN}\r\n");
    let progress = "/opds/api/v2/series/4c6f77/read-progress/tachiyomi";
    for path in ["/opds/api/v1/series/4c6f77", progress] {
        let heard = with(&format!("GET {path}"), &cookie).map(|asked| asked.key);
        assert_eq!(heard, Some(Key::Token(TOKEN.into())), "{path}");
    }
    assert!(with(&format!("PUT {progress}"), &format!("{cookie}content-length: 30\r\n")).is_some());
    let book = "ab".repeat(32);
    for path in [
        "/opds/api/v1/libraries",
        "/opds/api/v1/genres",
        "/opds/api/v1/collections",
        "/opds/api/v1/series/4c6f77/books",
        "/opds/api/v1/series/4c6f77/thumbnail",
        &format!("/opds/api/v1/books/{book}/pages"),
        &format!("/opds/api/v1/books/{book}/pages/1"),
    ] {
        assert!(with(&format!("GET {path}"), &cookie).is_none(), "{path}");
    }
    assert!(with("POST /opds/api/v1/series/list", &format!("{cookie}content-length: 30\r\n")).is_none());
    for bad in [
        "cookie: ferry-place=\r\n".to_string(),
        "cookie: ferry-place=secret\r\n".into(),
        format!("cookie: xferry-place={TOKEN}\r\n"),
        format!("cookie: ferry-place={TOKEN}; ferry-place={TOKEN}\r\n"),
        format!("{cookie}{cookie}"),
    ] {
        assert!(with(&format!("GET {progress}"), &bad).is_none(), "{bad}");
    }
}
