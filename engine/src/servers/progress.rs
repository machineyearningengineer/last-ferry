//! A one-off comparison for a kept book. Only the person reading it can ask for a change.
use super::{Action, Answer, Asked, Book, Does, Kind, Line, Need, R, Server, Value, json, keep, may};
use crate::shelf::Work;

pub(crate) const PROGRESS: Action = Action {
    name: "server-progress",
    says: "Compare one kept comic with Komga or Kavita. Only --send sends your page or completion and the server’s own book IDs. Only --take advances your place here. Neither rewinds",
    needs: &[
        Need { name: "at", kind: Kind::Text, must: true, says: "The page it’s on, from browse" },
        Need { name: "book", kind: Kind::Text, must: true, says: "A book kept from that page" },
        may("send", Kind::Yes, "Advance your place on that server"),
        may("take", Kind::Yes, "Advance your place here"),
    ],
    does: Does::Keys,
    run: exchange,
};

const WRONG: &str = "The server’s copy doesn’t match the comic you kept";
const UNKNOWN: &str = "This comic can’t exchange reading progress";
const MISSING: &str = "Keep this comic from that server on this device first";

// The only identifier we get from the caller is a local book ID. Recover the server's own IDs from its current catalogue.
enum Target<'a> {
    Komga { root: &'a str, id: String },
    Kavita { root: &'a str, key: &'a str, library: u32, series: u32, volume: u32, chapter: u32, count: u32 },
}

fn token(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn target<'a>(line: &'a Line, path: &str, book: &Book) -> Option<Target<'a>> {
    let base = line.path();
    if let Some(root) = base.strip_suffix("/opds/v1.2/catalog") {
        let rest = path.strip_prefix(root)?.strip_prefix("/opds/v1.2/books/")?;
        let (id, _) = rest.split_once("/file/")?;
        return token(id).then(|| Target::Komga { root, id: id.into() });
    }
    let (root, key) = base.rsplit_once("/api/opds/")?;
    if !token(key) {
        return None;
    }
    let parts: Vec<_> = path.strip_prefix(base)?.split('/').collect();
    let ["", "series", series, "volume", volume, "chapter", chapter, "download", ..] = parts.as_slice() else {
        return None;
    };
    let (stream, count) = book.stream.as_ref()?;
    let url = line.follow(path, stream)?;
    let query = url.strip_prefix(base)?.strip_prefix("/image?")?;
    let number = |name: &str| {
        query.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name)?.1.parse::<u32>().ok()
    };
    let (series, volume, chapter) = (series.parse().ok()?, volume.parse().ok()?, chapter.parse().ok()?);
    if (number("seriesId")?, number("volumeId")?, number("chapterId")?) != (series, volume, chapter) {
        return None;
    }
    Some(Target::Kavita { root, key, library: number("libraryId")?, series, volume, chapter, count: *count })
}

pub(super) fn supported(line: &Line, path: &str, book: &Book) -> bool {
    target(line, path, book).is_some()
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Place {
    done: bool,
    page: u32,
}
impl Place {
    fn local(work: &Work, count: u32) -> Self {
        Self { done: work.at.done, page: if work.at.done { count } else { work.at.page.unwrap_or(0) } }
    }
    fn name(self) -> String {
        if self.done {
            "Finished".into()
        } else if self.page == 0 {
            "Not started".into()
        } else {
            format!("Page {}", self.page)
        }
    }
}
impl Target<'_> {
    fn read(&self, line: &Line, pages: u32) -> R<Place> {
        let ask = |path: &str, key| -> R<Value> {
            Ok(serde_json::from_slice(&line.progress(path, key, None)?).map_err(|_| UNKNOWN)?)
        };
        match self {
            Self::Komga { root, id } => {
                let book = ask(&format!("{root}/api/v1/books/{id}"), None)?;
                if book["id"] != id.as_str() || book["media"]["pagesCount"] != pages {
                    return Err(WRONG.into());
                }
                let progress = &book["readProgress"];
                if progress.is_null() {
                    return Ok(Place { done: false, page: 0 });
                }
                let done = progress["completed"].as_bool().ok_or(UNKNOWN)?;
                let page = progress["page"].as_u64().filter(|n| *n <= u64::from(pages)).ok_or(WRONG)?;
                Ok(Place { done, page: if done { pages } else { page as u32 } })
            }
            Self::Kavita { root, key, series, volume, chapter, library, count } => {
                if *count != pages {
                    return Err(WRONG.into());
                }
                let saved = ask(&format!("{root}/api/Reader/get-progress?chapterId={chapter}"), Some(*key))?;
                let page = saved["pageNum"].as_u64().filter(|n| *n <= u64::from(pages)).ok_or(WRONG)? as u32;
                for (field, id) in
                    [("libraryId", library), ("seriesId", series), ("volumeId", volume), ("chapterId", chapter)]
                {
                    if saved[field] != *id && !(page == 0 && saved[field] == 0) {
                        return Err(WRONG.into());
                    }
                }
                // Kavita counts from zero. Zero also stands for no progress. The page count itself means finished.
                let done = page == pages;
                Ok(Place { done, page: if page == 0 || done { page } else { page + 1 } })
            }
        }
    }
    fn can_send(&self, place: Place) -> bool {
        place.done || place.page > if matches!(self, Self::Kavita { .. }) { 1 } else { 0 }
    }
    fn send(&self, line: &Line, place: Place) -> R<()> {
        match self {
            Self::Komga { root, id } => {
                let body = if place.done { json!({"completed":true}) } else { json!({"page":place.page}) };
                line.progress(&format!("{root}/api/v1/books/{id}/read-progress"), None, Some(&body.to_string()))?;
            }
            Self::Kavita { root, key, library, series, volume, chapter, count } => {
                let n = if place.done { *count } else { place.page.saturating_sub(1) };
                let body =
                    json!({"chapterId":chapter,"volumeId":volume,"seriesId":series,"libraryId":library,"pageNum":n});
                let reply =
                    line.progress(&format!("{root}/api/Reader/progress"), Some(key), Some(&body.to_string()))?;
                if !reply.is_empty() && serde_json::from_slice::<Value>(&reply).ok() != Some(Value::Bool(true)) {
                    return Err(UNKNOWN.into());
                }
            }
        }
        Ok(())
    }
}

fn exchange(a: &Asked) -> R<Answer> {
    let (send, take) = (a.yes("send"), a.yes("take"));
    if send && take {
        return Err("Choose either --send or --take".into());
    }
    let (server, spot) = Server::find(a.home, a.text("at").unwrap_or_default())?;
    server.require("progress.read")?;
    if send {
        server.require("progress.write")?;
    }
    let id = a.text("book").ok_or(MISSING)?;
    let shelf = a.shelf()?;
    let same = keep::kept(&shelf, &server, id)?.ok_or(MISSING)?;
    let page = server.page(&spot)?;
    let source = page
        .feed
        .books
        .iter()
        .find_map(|book| {
            let (local, path) = server.book(&page, book)?;
            if local != id {
                return None;
            }
            target(&server.line, &path, book)
        })
        .ok_or(UNKNOWN)?;
    let kept = || -> R<Work> { shelf.like(&same)?.into_iter().find(|w| w.here()).ok_or_else(|| MISSING.into()) };
    let pages = u32::try_from(kept()?.pages).ok().filter(|n| *n > 0).ok_or(WRONG)?;
    let mut remote = source.read(&server.line, pages)?;
    let work = kept()?;
    let mut local = Place::local(&work, pages);
    if send && local > remote && source.can_send(local) {
        source.send(&server.line, local)?;
        remote = local;
    } else if take && remote > local {
        shelf.read_to(&work, remote.page, !remote.done)?;
        local = remote;
    }
    let message = format!("Here: {}. On {}: {}.", local.name(), server.name, remote.name());
    let data = json!({"here":local.name(),"there":remote.name(),"server":server.name,"send":local > remote && source.can_send(local),"take":remote > local});
    Ok(Answer::new(data, message))
}
