//! What another reading app may ask, and what's turned away before anybody looks at its password.
use ferry_integrations::apps::{Ask, Asked, MOST, asked};

fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nhost: 192.168.1.4:7077\r\nauthorization: Basic ZmVycnk6YWJj\r\n\r\n")
}
fn ask(path: &str) -> Option<Ask> {
    asked(get(path).as_bytes()).map(|asked| asked.ask)
}

#[test]
fn each_address_means_one_thing() {
    let book = "ab".repeat(32);
    let place = |place: &str, after: &str| Some(Ask::Series { place: place.into(), after: after.into() });
    assert_eq!(ask("/opds"), Some(Ask::Home));
    assert_eq!(ask("/opds/all"), Some(Ask::All { after: String::new() }));
    assert_eq!(ask("/opds/all?after=00ff"), Some(Ask::All { after: "00ff".into() }));
    assert_eq!(ask("/opds/added?after=01"), Some(Ask::Added { after: "01".into() }));
    assert_eq!(ask("/opds/reading"), Some(Ask::Reading));
    assert_eq!(ask("/opds/series/4c6f77"), place("4c6f77", ""));
    assert_eq!(ask("/opds/series/4c6f77?after=02"), place("4c6f77", "02"));
    assert_eq!(ask("/opds/cover/4c6f77"), Some(Ask::Cover { place: "4c6f77".into() }));
    assert_eq!(ask(&format!("/opds/page/{book}/0")), Some(Ask::Page { book: book.clone(), page: 0 }));
    assert_eq!(ask(&format!("/opds/page/{book}/12?width=800")), Some(Ask::Page { book: book.clone(), page: 12 }));
    assert_eq!(ask(&format!("/opds/book/{book}.cbz")), Some(Ask::Book { book }));
}

#[test]
fn words_are_read_in_any_language_or_not_at_all() {
    let words = |text: &str| Some(Ask::Find { words: text.into() });
    assert_eq!(ask("/opds/find?words=low%20tide"), words("low tide"));
    assert_eq!(ask("/opds/find?words=low+tide"), words("low tide"));
    assert_eq!(ask("/opds/find?words=%E6%B5%B7"), words("海"));
    for bad in ["%", "%2", "%zz", "%ff", "%+1", &"a".repeat(MOST + 1)] {
        assert_eq!(ask(&format!("/opds/find?words={bad}")), None, "{bad}");
    }
}

#[test]
fn nothing_else_on_the_shelf_can_be_reached() {
    let print = "ab".repeat(32);
    let others = ["/", "/who", "/state", "/works", "/places", "/shelf.js", "/opdsx", "/opds/", "/opds/../state"];
    let named = ["f", "have", "work", "verified", "pair", "line", "meet"].map(|kind| format!("/{kind}/{print}"));
    for path in others.into_iter().map(String::from).chain(named) {
        assert_eq!(ask(&path), None, "{path}");
    }
}

#[test]
fn an_address_that_is_nearly_right_is_wrong() {
    let book = "ab".repeat(32);
    for path in [
        "/opds/all?after=0",
        "/opds/all?after=0G",
        "/opds/all?after=AB",
        "/opds/all?before=00",
        "/opds/series/",
        "/opds/series/xyz",
        "/opds/series/4c/6f",
        "/opds/book/ab.cbz",
        &format!("/opds/book/{book}"),
        &format!("/opds/page/{book}"),
        &format!("/opds/page/{book}/-1"),
        &format!("/opds/page/{book}/+1"),
        &format!("/opds/page/{book}/4294967296"),
        &format!("/opds/series/{}", "ab".repeat(MOST)),
    ] {
        assert_eq!(ask(path), None, "{path}");
    }
}

#[test]
fn a_password_comes_once_or_not_at_all() {
    let with = |lines: &str| asked(format!("GET /opds HTTP/1.1\r\n{lines}\r\n").as_bytes()).map(|a| a.basic);
    assert_eq!(with("Authorization: Basic abc=\r\n"), Some("abc=".into()));
    assert_eq!(with("authorization:basic abc=\r\n"), Some("abc=".into()));
    for bad in ["", "authorization: Bearer abc\r\n", "authorization: Basic\r\n", "authorization: Basic \r\n"] {
        assert_eq!(with(bad), None, "{bad}");
    }
    assert_eq!(with("authorization: Basic a\r\nAuthorization: Basic b\r\n"), None);
}

#[test]
fn it_only_ever_reads() {
    for method in ["POST", "PUT", "DELETE", "PATCH", "OPTIONS", "get"] {
        assert_eq!(asked(get("/opds").replacen("GET", method, 1).as_bytes()), None, "{method}");
    }
    let with = |line: &str| asked(get("/opds").replacen("\r\n\r\n", &format!("\r\n{line}\r\n\r\n"), 1).as_bytes());
    assert!(with("content-length: 0").is_some());
    for bad in [
        "content-length: 1",
        "content-length: x",
        "transfer-encoding: chunked",
        "content-length: 0\r\ncontent-length: 5",
    ] {
        assert_eq!(with(bad), None, "{bad}");
    }
    for bad in [&b"\xff"[..], b"", b"GET", b"GET /opds", b"GET /opds HTTP/2\r\n\r\n", b"GET  /opds HTTP/1.1\r\n\r\n"] {
        assert_eq!(asked(bad), None);
    }
}

#[test]
fn head_and_a_line_that_closes_are_heard() {
    let Asked { only_head, stay, .. } = asked(get("/opds").as_bytes()).unwrap();
    assert!(!only_head && stay);
    assert!(asked(get("/opds").replacen("GET", "HEAD", 1).as_bytes()).unwrap().only_head);
    let close = get("/opds").replacen("\r\n\r\n", "\r\nConnection: Close\r\n\r\n", 1);
    assert!(!asked(close.as_bytes()).unwrap().stay);
    assert!(!asked(get("/opds").replace("HTTP/1.1", "HTTP/1.0").as_bytes()).unwrap().stay);
}
