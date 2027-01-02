//! What Mihon may ask of your own shelf. It already reads from a Komga server, so this is the part of Komga's words it uses.
//! Who's asking is for the caller to check, before it answers and before it says what was wrong.
extern crate alloc;
use crate::{
    apps::{book, hex},
    head::{Top, number},
    sync,
};
use alloc::string::String;

/// The most an app may say after a question.
pub const MOST: u64 = 16 << 10;
/// What the cookie is called.
pub const COOKIE: &str = "ferry-place";

/// One thing Mihon can ask for. Places are in hex, as the shelf wrote them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    /// Which libraries there are.
    Libraries,
    /// A list of words that Ferry keeps none of.
    NoWords,
    /// A list of things that Ferry has none of.
    NoRows,
    /// Some series. What to look for comes after the request.
    List {
        /// The first is 0.
        page: u32,
        /// The latest first, instead of by name.
        added: bool,
    },
    /// What's known about a series.
    Series {
        /// Which one.
        place: String,
    },
    /// The picture on the front of it.
    Cover {
        /// Which series.
        place: String,
    },
    /// The chapters in it.
    Chapters {
        /// Which series.
        place: String,
    },
    /// How many pages a chapter has, and what each one is.
    Pages {
        /// What the chapter's pages are, together.
        book: String,
    },
    /// One page.
    Page {
        /// What the chapter's pages are, together.
        book: String,
        /// The first is 1.
        page: u32,
    },
    /// How far you are in a series.
    Progress {
        /// Which one.
        place: String,
    },
    /// The last chapter you finished in a series. Its number comes after the request.
    Reached {
        /// Which one.
        place: String,
    },
}
/// What they showed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Key {
    /// The whole password, which opens everything here.
    Password(String),
    /// The MD5 of it in hex, from a cookie. It only opens one series, and your place in it.
    Token(String),
}
/// A question that makes sense. It isn't a reason to answer it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asked {
    /// What they want.
    pub ask: Ask,
    /// Why they may have it.
    pub key: Key,
    /// How many bytes come after the request.
    pub size: u64,
    /// They may ask something else on this line.
    pub stay: bool,
}

/// Reads the top of a request. Nothing, if it isn't one of these, or came without a key that opens it.
pub fn asked(head: &[u8]) -> Option<Asked> {
    let top = Top::read(head)?;
    let (path, query) = top.path.split_once('?').unwrap_or((top.path, ""));
    let path = path.strip_prefix("/opds/api/")?;
    let ask = match (top.method, top.size) {
        ("GET", 0) => look(path)?,
        ("POST", 1..=MOST) => match path {
            "v1/series/list" => list(query)?,
            "v1/books/list" => Ask::NoRows,
            _ => return None,
        },
        ("PUT", 1..=MOST) => Ask::Reached { place: progress(path)? },
        _ => return None,
    };
    let key = match top.one("x-api-key") {
        Some(key) if !key.is_empty() => Key::Password(key.into()),
        _ if matches!(ask, Ask::Series { .. } | Ask::Progress { .. } | Ask::Reached { .. }) => {
            Key::Token(token(top.one("cookie")?)?)
        }
        _ => return None,
    };
    Some(Asked { ask, key, size: top.size, stay: top.stay })
}
fn look(path: &str) -> Option<Ask> {
    if let Some(place) = progress(path) {
        return Some(Ask::Progress { place });
    }
    let path = path.strip_prefix("v1/")?;
    let (kind, rest) = path.split_once('/').unwrap_or((path, ""));
    let (name, part) = rest.split_once('/').unwrap_or((rest, ""));
    Some(match (kind, name, part) {
        ("libraries", "", "") => Ask::Libraries,
        ("genres" | "tags" | "publishers" | "authors", "", "") => Ask::NoWords,
        ("collections" | "readlists", "", "") => Ask::NoRows,
        ("series", place, "") => Ask::Series { place: hex(place)? },
        ("series", place, "thumbnail") => Ask::Cover { place: hex(place)? },
        ("series", place, "books") => Ask::Chapters { place: hex(place)? },
        ("books", name, "pages") => Ask::Pages { book: book(name)? },
        ("books", name, part) => {
            let page = number(part.strip_prefix("pages/")?).filter(|page| *page > 0)?;
            Ask::Page { book: book(name)?, page }
        }
        _ => return None,
    })
}
fn progress(path: &str) -> Option<String> {
    hex(path.strip_prefix("v2/series/")?.strip_suffix("/read-progress/tachiyomi")?)
}
fn list(query: &str) -> Option<Ask> {
    let (mut page, mut added) = (0, false);
    for (name, value) in query.split('&').filter_map(|one| one.split_once('=')) {
        match name {
            "page" => page = number(value)?,
            "sort" => added = value.starts_with("lastModifiedDate") || value.starts_with("createdDate"),
            _ => {}
        }
    }
    Some(Ask::List { page, added })
}
fn token(cookies: &str) -> Option<String> {
    let mut all = cookies.split(';').filter_map(|one| one.trim().strip_prefix(COOKIE)?.strip_prefix('='));
    let token = all.next().filter(|_| all.next().is_none())?;
    sync::book(token)
}
