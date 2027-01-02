//! What another reading app, such as KOReader, may ask of your own shelf. It's a catalogue in OPDS, and nothing here leads to
//! anything else a ferry has. Who's asking is for the caller to check, before it answers and before it says what was wrong.
extern crate alloc;
use alloc::{string::String, vec::Vec};

/// The longest name, search or place in an address, as it's written there.
pub const MOST: usize = 4 << 10;

/// One thing an app can ask for. Places and where to carry on from are in hex, as the shelf wrote them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    /// The ways in.
    Home,
    /// Every series by name.
    All {
        /// Where the last screen ended.
        after: String,
    },
    /// Every series, the latest first.
    Added {
        /// Where the last screen ended.
        after: String,
    },
    /// What to carry on with.
    Reading,
    /// Anything called something like this.
    Find {
        /// What they typed.
        words: String,
    },
    /// The chapters in one series.
    Series {
        /// Which one.
        place: String,
        /// Where the last screen ended.
        after: String,
    },
    /// The picture on the front of a series.
    Cover {
        /// Which series.
        place: String,
    },
    /// One page of a chapter.
    Page {
        /// What the chapter's pages are, together.
        book: String,
        /// The first is 0.
        page: u32,
    },
    /// A whole chapter, as the file it's in.
    Book {
        /// What the chapter's pages are, together.
        book: String,
    },
}
/// A question that makes sense. It isn't a reason to answer it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asked {
    /// What they want.
    pub ask: Ask,
    /// The name and password, still wrapped up.
    pub basic: String,
    /// They only want to know how big it is.
    pub only_head: bool,
    /// They may ask something else on this line.
    pub stay: bool,
}

/// Reads the top of a request. Nothing, if it isn't for the catalogue, isn't only reading, or came without a password.
pub fn asked(head: &[u8]) -> Option<Asked> {
    let mut lines = core::str::from_utf8(head).ok()?.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path, version, None) = (first.next()?, first.next()?, first.next()?, first.next()) else {
        return None;
    };
    let only_head = match method {
        "GET" => false,
        "HEAD" => true,
        _ => return None,
    };
    let mut stay = match version {
        "HTTP/1.1" => true,
        "HTTP/1.0" => false,
        _ => return None,
    };
    let ask = address(path)?;
    let mut basic = None;
    for (name, value) in lines.filter_map(|line| line.split_once(':')) {
        let value = value.trim();
        if name.eq_ignore_ascii_case("authorization") {
            let (kind, secret) = value.split_once(' ')?;
            if basic.is_some() || !kind.eq_ignore_ascii_case("basic") || secret.is_empty() {
                return None;
            }
            basic = Some(String::from(secret));
        } else if name.eq_ignore_ascii_case("transfer-encoding")
            || name.eq_ignore_ascii_case("content-length") && value != "0"
        {
            return None;
        } else if name.eq_ignore_ascii_case("connection") && value.eq_ignore_ascii_case("close") {
            stay = false;
        }
    }
    Some(Asked { ask, basic: basic?, only_head, stay })
}

fn address(whole: &str) -> Option<Ask> {
    let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
    let rest = path.strip_prefix("/opds")?;
    if rest.is_empty() {
        return Some(Ask::Home);
    }
    let after = || if query.is_empty() { Some(String::new()) } else { hex(query.strip_prefix("after=")?) };
    let (kind, name) = rest.strip_prefix('/')?.split_once('/').unwrap_or((rest.get(1..)?, ""));
    Some(match (kind, name) {
        ("all", "") => Ask::All { after: after()? },
        ("added", "") => Ask::Added { after: after()? },
        ("reading", "") => Ask::Reading,
        ("find", "") => Ask::Find { words: words(query.strip_prefix("words=")?)? },
        ("series", place) => Ask::Series { place: hex(place)?, after: after()? },
        ("cover", place) => Ask::Cover { place: hex(place)? },
        ("page", name) => {
            let (name, page) = name.split_once('/')?;
            // `parse` takes a plus, and there's only one way to write an address.
            let page = page.bytes().all(|b| b.is_ascii_digit()).then(|| page.parse().ok())??;
            Ask::Page { book: book(name)?, page }
        }
        ("book", name) => Ask::Book { book: book(name.strip_suffix(".cbz")?)? },
        _ => return None,
    })
}
fn hex(text: &str) -> Option<String> {
    let fits = !text.is_empty() && text.len() <= MOST && text.len().is_multiple_of(2);
    (fits && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| text.into())
}
fn book(text: &str) -> Option<String> {
    hex(text).filter(|text| text.len() == 64)
}
/// What somebody typed, out of an address.
fn words(text: &str) -> Option<String> {
    if text.len() > MOST {
        return None;
    }
    let digit = |b: Option<u8>| char::from(b?).to_digit(16).and_then(|n| u8::try_from(n).ok());
    let (mut out, mut rest) = (Vec::new(), text.bytes());
    while let Some(b) = rest.next() {
        out.push(match b {
            b'%' => digit(rest.next())?.checked_mul(16)?.checked_add(digit(rest.next())?)?,
            b'+' => b' ',
            _ => b,
        });
    }
    String::from_utf8(out).ok()
}
