//! Reads a page of a server's catalogue. Komga, Kavita, Suwayomi and many others write it the same way, called OPDS.
//!
//! A stranger wrote it. Nothing here fetches anything, and whatever isn't understood is left out.
use roxmltree::{Document, Node, ParsingOptions};

/// More than any screen, and few enough to hold.
const MOST: u32 = 200_000;

/// What a file is, as far as the server says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Holds {
    /// Something Ferry may be able to open.
    Comic,
    /// Something this version can't open yet, and what it is.
    Later(&'static str),
    /// It's on the server's list, but the server hasn't fetched it.
    Nothing,
}
#[derive(Debug, PartialEq)]
pub(crate) struct Book {
    pub(crate) details: Option<Box<Details>>,
    pub(crate) title: String,
    /// Where the file is, as it was written.
    pub(crate) link: String,
    pub(crate) holds: Holds,
    pub(crate) stream: Option<(String, u32)>,
}
/// One page.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Feed {
    pub(crate) title: String,
    /// The program that wrote it.
    pub(crate) by: String,
    /// The title and the link of each.
    pub(crate) folders: Vec<(String, String)>,
    pub(crate) books: Vec<Book>,
    pub(crate) next: Option<String>,
    pub(crate) search: Option<String>,
}

fn page(raw: &[u8]) -> Option<Document<'_>> {
    let text = std::str::from_utf8(raw).ok()?.trim_start_matches('\u{feff}');
    Document::parse_with_options(text, ParsingOptions { nodes_limit: MOST, ..Default::default() }).ok()
}
fn child<'a>(of: Node<'a, 'a>, name: &'a str) -> impl Iterator<Item = Node<'a, 'a>> {
    of.children().filter(move |n| n.tag_name().name() == name)
}
/// Words on one line, without the marks some servers put in front to say how far you've read.
fn title(of: Node) -> String {
    let said = child(of, "title").next().and_then(|t| t.text()).unwrap_or("");
    let words = said.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty());
    let mark = |word: &&str| {
        let inside = word.strip_prefix('[').and_then(|w| w.strip_suffix(']')).unwrap_or(word);
        !inside.is_empty()
            && inside
                .chars()
                .all(|c| matches!(c, '\u{2190}'..='\u{21ff}' | '\u{25a0}'..='\u{25ff}' | '\u{2b00}'..='\u{2bff}'))
    };
    let all: Vec<&str> = words.collect();
    let from = usize::from(all.len() > 1 && all.first().is_some_and(mark));
    all.get(from..).unwrap_or_default().join(" ").chars().take(300).collect()
}
struct Link<'a> {
    rel: &'a str,
    kind: &'a str,
    to: &'a str,
}
fn links<'a>(of: Node<'a, 'a>) -> impl Iterator<Item = Link<'a>> {
    child(of, "link").filter_map(|n| {
        let to = n.attribute("href").filter(|to| !to.is_empty() && to.len() < 4000)?;
        Some(Link { rel: n.attribute("rel").unwrap_or(""), kind: n.attribute("type").unwrap_or(""), to })
    })
}
/// What's behind a link to a file, from what the server says it is and from its name.
fn holds(link: &Link) -> Holds {
    let kind = link.kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let path = link.to.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let is = |kinds: &[&str], ends: &[&str]| {
        kinds.iter().any(|k| kind.ends_with(k)) || ends.iter().any(|e| path.ends_with(e))
    };
    if is(&["epub+zip"], &[".epub"]) {
        Holds::Later("an EPUB")
    } else if is(&["/pdf"], &[".pdf"]) {
        Holds::Later("a PDF")
    } else if is(&["cbr", "rar", "rar-compressed", "comicbook-rar"], &[".cbr", ".rar"]) {
        Holds::Later("a CBR")
    } else if is(&["cb7", "7z-compressed"], &[".cb7", ".7z"]) {
        Holds::Later("a CB7")
    } else if is(&["mobipocket-ebook", "azw3", "amazon.ebook"], &[".mobi", ".azw3", ".azw"]) {
        Holds::Later("a Kindle book")
    } else {
        Holds::Comic
    }
}
/// A fragment never reaches the server. Strip it before looking for the page number.
/// Some catalogues ask the server to update progress along with a file. Decline that option only.
pub(crate) fn without_progress(link: &str) -> String {
    let link = link.split_once('#').map_or(link, |(before, _)| before);
    let Some((path, query)) = link.split_once('?') else { return link.into() };
    let fields = query.split('&').map(|field| {
        let name = field.split_once('=').map_or(field, |(name, _)| name);
        if name.eq_ignore_ascii_case("markAsRead") { format!("{name}=false") } else { field.to_owned() }
    });
    format!("{path}?{}", fields.collect::<Vec<_>>().join("&"))
}

/// Only plain text from the entry itself. Feed authors are often the server software.
#[derive(Debug, PartialEq, serde::Serialize)]
pub(crate) struct Details {
    creator: String,
    summary: String,
    genres: String,
}

fn details(entry: Node) -> Box<Details> {
    let plain = |n: Node| {
        if n.children().any(|c| c.is_element()) || n.attribute("type").is_some_and(|t| t != "text") {
            return None;
        }
        n.text().filter(|s| s.len() <= 4096).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    let names = child(entry, "author")
        .filter_map(|a| child(a, "name").next())
        .filter_map(plain)
        .filter(|s| crate::correct::title(s))
        .take(3)
        .collect::<Vec<_>>()
        .join(", ");
    let creator = if crate::correct::title(&names) { names } else { String::new() };
    let summary = child(entry, "summary")
        .next()
        .and_then(plain)
        .filter(|s| s.len() <= 500 && !s.chars().any(char::is_control))
        .unwrap_or_default();
    let genres = child(entry, "category")
        .filter_map(|n| n.attribute("label").or_else(|| n.attribute("term")))
        .filter(|s| s.len() <= 500)
        .filter_map(crate::shelf::liked::tag)
        .take(12)
        .collect::<Vec<_>>()
        .join(", ");
    Box::new(Details { creator, summary, genres })
}

/// Nothing, if it isn't a catalogue.
pub(crate) fn read(raw: &[u8]) -> Option<Feed> {
    catalogue(raw, false)
}

pub(crate) fn catalogue(raw: &[u8], search: bool) -> Option<Feed> {
    let page = page(raw)?;
    let root = page.root_element();
    if root.tag_name().name() != "feed" {
        return None;
    }
    let by = child(root, "author").next().and_then(|a| child(a, "name").next()?.text()).unwrap_or("");
    let mut out = Feed { title: title(root), by: by.trim().chars().take(60).collect(), ..Feed::default() };
    for link in links(root) {
        match link.rel {
            "next" => out.next = Some(link.to.into()),
            "search" if out.search.is_none() || link.kind.contains("atom+xml") => out.search = Some(link.to.into()),
            _ => {}
        }
    }
    for entry in child(root, "entry") {
        let title = title(entry);
        if title.is_empty() {
            continue;
        }
        let metadata = || (search && out.books.len() < 5).then(|| details(entry));
        // Only what's free to take. A shop says so with another word at the end.
        let file = |l: &Link| l.rel.ends_with("/acquisition") || l.rel.ends_with("/acquisition/open-access");
        let mut files: Vec<(Link, Holds)> =
            links(entry).filter(file).map(|l| (holds(&l), l)).map(|(h, l)| (l, h)).collect();
        files.sort_by_key(|(_, holds)| *holds != Holds::Comic);
        if let Some((link, holds)) = files.into_iter().next() {
            let stream = child(entry, "link").find_map(|node| {
                let href = node.attribute("href")?;
                let pages = node.attribute(("http://vaemendis.net/opds-pse/ns", "count"))?.parse().ok()?;
                (node.attribute("rel")? == "http://vaemendis.net/opds-pse/stream" && href.len() < 4000)
                    .then(|| (href.to_owned(), pages))
            });
            out.books.push(Book { details: metadata(), title, link: link.to.into(), holds, stream });
            continue;
        }
        let inside = |l: &Link| {
            l.kind.contains("atom+xml") && !matches!(l.rel, "self" | "alternate" | "start" | "up" | "related")
        };
        let Some(link) = links(entry).find(inside) else { continue };
        if link.kind.contains("type=entry") {
            out.books.push(Book {
                details: metadata(),
                title,
                link: link.to.into(),
                holds: Holds::Nothing,
                stream: None,
            });
        } else {
            out.folders.push((title, link.to.into()));
        }
    }
    Some(out)
}
/// How to search, from the page that says so. The words go where it says `{searchTerms}`.
pub(crate) fn search(raw: &[u8]) -> Option<String> {
    let page = page(raw)?;
    let all = child(page.root_element(), "Url").filter_map(|n| Some((n.attribute("type")?, n.attribute("template")?)));
    let (_, to) = all.filter(|(_, to)| to.contains(TERMS)).max_by_key(|(kind, _)| kind.contains("atom+xml"))?;
    Some(to.into())
}
const TERMS: &str = "{searchTerms}";
/// A search with these words in it. Whatever else it could be told is left empty.
pub(crate) fn asked(template: &str, words: &str) -> Option<String> {
    if !template.contains(TERMS) {
        return None;
    }
    let (mut out, mut rest) = (String::new(), template);
    while let Some((before, after)) = rest.split_once('{') {
        let (name, more) = after.split_once('}')?;
        out += before;
        out += if name == "searchTerms" { words } else { "" };
        rest = more;
    }
    Some(out + rest)
}
/// Whether this path is one series. All three put its number after `/series/`.
fn one(path: &str) -> bool {
    let after = path.split('?').next().and_then(|p| p.split_once("/series/")).map_or("", |(_, rest)| rest);
    after.split('/').next().is_some_and(|id| id.bytes().any(|b| b.is_ascii_digit()))
}
/// What the series is called, if that's what this is. `opened` is what you pressed and `feed` what the page calls itself.
/// Either may have more on it: Kavita writes `Harbour Lights (4)` and then `Harbour Lights - Storyline`.
pub(crate) fn series(path: &str, opened: &str, feed: &str) -> Option<String> {
    if !one(path) {
        return None;
    }
    let short = opened.rsplit_once(" (").filter(|(_, n)| n.trim_end_matches(')').bytes().all(|b| b.is_ascii_digit()));
    let short = short.map(|(name, _)| name).filter(|name| !feed.starts_with(opened) && feed.starts_with(name));
    Some(short.unwrap_or(opened).to_string()).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn real(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../ferry/servers/{name}.xml", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
    fn titles(feed: &Feed) -> Vec<&str> {
        feed.books.iter().map(|b| b.title.as_str()).collect()
    }
    #[test]
    fn what_real_servers_write_is_understood() {
        for (name, by, folders) in
            [("komga-root", "Komga", 9), ("kavita-root", "Kavita", 7), ("suwayomi-root", "Suwayomi", 9)]
        {
            let feed = read(&real(name)).unwrap();
            assert_eq!((feed.by.as_str(), feed.books.len()), (by, 0));
            assert!(feed.folders.len() == folders && feed.search.is_some(), "{feed:?}");
        }
        let komga = read(&real("komga-series")).unwrap();
        assert_eq!(
            (komga.title.as_str(), titles(&komga)),
            ("Harbour Lights", vec!["Part 1", "Part 2", "Part 3", "Part 4"])
        );
        let kavita = read(&real("kavita-series")).unwrap();
        assert_eq!(titles(&kavita)[0], "Harbour Lights - Chapter 1", "the mark in front is gone");
        let book = &read(&real("kavita-book")).unwrap().books[0];
        assert_eq!((book.title.contains('&'), book.holds), (true, Holds::Later("an EPUB")));
        let suwayomi = read(&real("suwayomi-series")).unwrap();
        assert_eq!(suwayomi.books[0].title, "Chapter 4");
        assert!(suwayomi.books.iter().all(|b| b.holds == Holds::Nothing) && suwayomi.folders.is_empty());
        assert!(read(&real("komga-all")).unwrap().next.is_some());
    }
    #[test]
    fn only_search_results_offer_bounded_plain_entry_details() {
        let entry = r#"<entry><title>Bay</title><author><name>Ann Lee</name></author>
            <summary>A  ferry
            rides.</summary><category term="Trip" label="Travel"/><category term="bad,tag"/>
            <link rel="http://opds-spec.org/acquisition" href="/a.cbz"/></entry>"#;
        let data = format!("<feed><author><name>Server</name></author>{}</feed>", entry.repeat(6));
        assert!(read(data.as_bytes()).unwrap().books.iter().all(|b| b.details.is_none()));
        let page = catalogue(data.as_bytes(), true).unwrap();
        assert_eq!(page.books.len(), 6);
        assert!(page.books[5].details.is_none());
        let fields = page.books[0].details.as_ref().unwrap();
        assert_eq!(fields.creator, "Ann Lee");
        assert_eq!(fields.summary, "A ferry rides.");
        assert_eq!(fields.genres, "Travel");
        let markup =
            data.replace("<summary>", "<summary type='html'>").replace("<author><name>Ann Lee</name></author>", "");
        let books = catalogue(markup.as_bytes(), true).unwrap().books;
        let fields = books[0].details.as_ref().unwrap();
        assert!(fields.summary.is_empty() && fields.creator.is_empty());
    }

    #[test]
    fn a_search_has_the_words_in_it() {
        for name in ["komga-search", "kavita-search", "suwayomi-search"] {
            let to = asked(&search(&real(name)).unwrap(), "night%20garden").unwrap();
            assert!(to.contains("=night%20garden") && !to.contains('{'), "{to}");
        }
        assert_eq!(asked("/s?q={searchTerms}&p={startPage?}", "a").as_deref(), Some("/s?q=a&p="));
        assert_eq!(asked("/s", "a"), None);
    }
    #[test]
    fn a_series_is_called_the_same_wherever_you_found_it() {
        for (path, opened, feed, name) in [
            ("/opds/v1.2/series/0SN1C6XBD0KZW", "Harbour Lights", "Harbour Lights", Some("Harbour Lights")),
            ("~/series/2", "Harbour Lights (4)", "Harbour Lights - Storyline", Some("Harbour Lights")),
            (
                "/api/opds/v1.2/series/1/chapters?lang=en",
                "Harbour Lights",
                "Harbour Lights Chapters",
                Some("Harbour Lights"),
            ),
            ("~/series/9", "Akari (2024)", "Akari (2024) - Storyline", Some("Akari (2024)")),
            ("/opds/v1.2/series/latest", "Latest series", "Latest series", None),
            ("/opds/v1.2/books/latest", "Latest books", "Latest books", None),
        ] {
            assert_eq!(series(path, opened, feed).as_deref(), name, "{path}");
        }
    }
    #[test]
    fn marks_go_and_names_stay() {
        let named = |t: &str| read(format!("<feed><title>{t}</title></feed>").as_bytes()).unwrap().title;
        for (said, name) in [
            ("[●↧] Chapter 4", "Chapter 4"),
            ("⭕  Chapter 4", "Chapter 4"),
            ("[Oshi] 1", "[Oshi] 1"),
            ("★", "★"),
            ("[1] a", "[1] a"),
            ("◯", "◯"),
        ] {
            assert_eq!(named(said), name);
        }
    }
    proptest! {
        #[test]
        fn nothing_in_it_can_stop_ferry(cuts in proptest::collection::vec((0usize..9000, any::<u8>()), 0..12), text in ".{0,200}") {
            let mut raw = real("kavita-series");
            for (at, byte) in cuts {
                let at = at % raw.len();
                raw[at] = byte;
            }
            let _ = (read(&raw), search(&raw), read(text.as_bytes()), asked(&text, "x"), series(&text, &text, &text));
        }
    }
}
