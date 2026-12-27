//! Read one OPDS-PSE image without keeping the archive or updating local progress.
use super::{Action, Answer, Asked, Book, Does, Kind, Need, Page, R, Server, json, may};
use ferry_core::{archive::PAGE, picture};
use std::{io::Read, path::Path};

pub(crate) const STREAM: Action = Action {
    name: "server-page",
    says: "Ask for one picture. The server sees the page and may change your saved place. Older or unverified Kavita servers may ignore saveProgress=false",
    needs: &[
        Need { name: "at", kind: Kind::Text, must: true, says: "The catalogue page from browse" },
        Need { name: "book", kind: Kind::Text, must: true, says: "A book on that page with streaming available" },
        may("page", Kind::Number, "Which page, starting at 1. Omit for the first page"),
        Need { name: "to", kind: Kind::Text, must: true, says: "A new file for the picture, outside your shelf" },
        may("width", Kind::Number, "Maximum width for servers offering a choice, normally 1600 pixels"),
    ],
    does: Does::Keys,
    run: fetch,
};

// Ferry numbers pages from one. The page streaming extension numbers them from zero.
fn request(server: &Server, page: &Page, book: &Book, n: u64, width: u64) -> Option<(String, u32)> {
    let (link, count) = book.stream.as_ref()?;
    let mut link = crate::feed::without_progress(link);
    // Kavita 0.9.2 saves progress on GET unless the reader opts out. Its catalogue omits the flag.
    let path = server.line.follow(&page.path, &link)?;
    let route = path.split('?').next()?;
    if let Some((_, suffix)) = route.rsplit_once("/api/opds/")
        && let Some(key) = suffix.strip_suffix("/image")
        && !key.is_empty()
        && !key.contains('/')
    {
        let (base, query) = link.split_once('?')?;
        let mut fields: Vec<_> = query
            .split('&')
            .filter(|field| {
                let name = field.split_once('=').map_or(*field, |(k, _)| k);
                !crate::fetch::plainly(name).eq_ignore_ascii_case("saveProgress")
            })
            .collect();
        fields.push("saveProgress=false");
        link = format!("{base}?{}", fields.join("&"));
    }
    if !(1..=u64::from(*count)).contains(&n) || !link.contains("{pageNumber}") {
        return None;
    }
    let href = link.replace("{pageNumber}", &(n - 1).to_string()).replace("{maxWidth}", &width.to_string());
    if href.contains(['{', '}']) {
        return None;
    }
    Some((server.line.follow(&page.path, &href)?, *count))
}

pub(super) fn count(server: &Server, page: &Page, book: &Book) -> Option<u32> {
    request(server, page, book, 1, 1600).map(|(_, count)| count)
}

fn fetch(a: &Asked) -> R<Answer> {
    let (server, spot) = Server::find(a.home, a.text("at").unwrap_or_default())?;
    server.require("page.read")?;
    let id = a.text("book").unwrap_or_default();
    let n = a.number("page").unwrap_or(1);
    let width = a.number("width").unwrap_or(1600);
    let file = Path::new(a.text("to").unwrap_or_default());
    if n == 0 || !(1..=16384).contains(&width) {
        return Err("Pages start at 1. Choose a width between 1 and 16384 pixels".into());
    }
    let name = file.file_name().ok_or("Choose a new file for this picture")?;
    let parent = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize()?;
    if parent.starts_with(a.folder.canonicalize()?) || parent.starts_with(a.home.canonicalize()?) {
        return Err("Save this picture outside your shelf and Ferry's data folder".into());
    }
    let file = parent.join(name);
    if file.try_exists()? {
        return Err("Choose a file that doesn't exist yet".into());
    }
    let page = server.page(&spot)?;
    let (path, pages) = page
        .feed
        .books
        .iter()
        .find_map(|book| {
            let (local, _) = server.book(&page, book)?;
            if local != id {
                return None;
            }
            request(&server, &page, book, n, width)
        })
        .ok_or("This book can't stream that page. Check its page count with browse")?;
    let sent = server.line.file(&path)?;
    let mut bytes = Vec::new();
    sent.body.take(PAGE + 1).read_to_end(&mut bytes).map_err(|_| "The picture didn't finish arriving")?;
    if bytes.len() as u64 > PAGE || sent.bytes.is_some_and(|size| size != bytes.len() as u64) {
        return Err("That picture is incomplete or too large".into());
    }
    let (kind, size) = picture::look(&bytes).map_err(|_| "That page isn't a picture Ferry can open")?;
    let file = match file.extension() {
        None => file.with_extension(kind.ending()),
        Some(ext) if ext.eq_ignore_ascii_case(kind.ending()) => file,
        _ => return Err(format!("Choose a file ending in .{}", kind.ending()).into()),
    };
    crate::history::write_new(&file, &bytes)?;
    Ok(Answer::new(
        json!({"page": n, "pages": pages, "type": kind.mime(), "wide": size.wide, "tall": size.tall, "file": file}),
        format!("Page {n} of {pages} saved to {}", file.display()),
    ))
}
