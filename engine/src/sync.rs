//! Your place in KOReader, both ways. It syncs with a server of your choice (KOSync), and this is one, for the chapters it
//! downloaded from this shelf. It names a book by part of its MD5, so that's written down when a chapter is handed over.
use crate::{
    R,
    apps::App,
    share::Site,
    shelf::{Shelf, Work},
    wire::Wire,
};
use ferry_core::{Print, http::Refusal, name};
use ferry_integrations::sync::{self, Ask, Asked, LOOK, LOOKS};
use md5::{Digest, Md5};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

/// What this ferry calls itself. An app leaves out what it said itself, so this can't be the name of one.
const ME: &str = "Ferry";

/// Answers an app that showed its password.
pub(crate) fn serve(site: &Site, s: &mut impl Wire, kept: &mut Vec<u8>, asked: &Asked, app: &App) -> io::Result<()> {
    let said = match &asked.ask {
        Ask::Known => Ok(json!({ "authorized": "OK" })),
        Ask::Get { book } => site.with(|shelf| now(shelf, book, app)),
        Ask::Put { size } => {
            let Some(raw) = app.rest(site, s, kept, *size).map_err(io::Error::other)? else {
                return s.write_all(Refusal::NotHere.reply().as_bytes());
            };
            site.with(|shelf| moved(shelf, &raw, app, &site.home))
        }
    };
    let Ok(said) = said.inspect_err(|e| eprintln!("ferry: {e}")) else {
        return s.write_all(Refusal::NotHere.reply().as_bytes());
    };
    let said = said.to_string();
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\ncache-control: no-store\r\n\
         x-content-type-options: nosniff\r\n\r\n",
        said.len()
    );
    s.write_all(&[head.as_bytes(), said.as_bytes()].concat())
}

/// What KOReader will call this file.
fn called(file: &mut File) -> io::Result<String> {
    let mut all = Md5::new();
    for at in LOOKS {
        file.seek(SeekFrom::Start(at))?;
        let mut some = Vec::new();
        if file.by_ref().take(LOOK).read_to_end(&mut some)? == 0 {
            break;
        }
        all.update(&some);
    }
    file.rewind()?;
    Ok(crate::answers::hex(&all.finalize()))
}
fn key(book: &str) -> String {
    format!("kosync {book}")
}
/// Remembers which chapter a file is, because the app only says what it calls the file.
pub(crate) fn handed(shelf: &Shelf, file: &mut File, same: &Print) -> R<()> {
    let book = called(file)?;
    let same = same.to_string();
    if told(shelf, &book)?.is_none_or(|row| row["same"] != same.as_str()) {
        shelf.set(&key(&book), &json!({ "same": same }).to_string())?;
    }
    Ok(())
}
/// What's written down about a book: the chapter it is, and the last place an app gave for it.
fn told(shelf: &Shelf, book: &str) -> R<Option<Value>> {
    Ok(shelf.own(&key(book))?.and_then(|row| serde_json::from_str(&row).ok()))
}
fn work(shelf: &Shelf, row: &Value, app: &App) -> R<Option<Work>> {
    let same = row["same"].as_str().and_then(Print::read);
    Ok(same.map(|same| shelf.book(&same, app.private)).transpose()?.flatten())
}
/// Ferry's number for each page, in the order the app shows them.
fn shown(shelf: &Shelf, work: &Work) -> R<Vec<u32>> {
    let mut all: Vec<_> = (1..).zip(shelf.pages_of(work.id)?).filter(|(_, page)| sync::counts(&page.name)).collect();
    all.sort_by(|(_, a), (_, b)| sync::order(&a.name, &b.name));
    Ok(all.into_iter().map(|(n, _)| n).collect())
}

/// Where you are in a book, or nothing if that isn't known.
fn now(shelf: &Shelf, book: &str, app: &App) -> R<Value> {
    let Some(row) = told(shelf, book)? else { return Ok(json!({})) };
    let Some(work) = work(shelf, &row, app)? else { return Ok(json!({})) };
    // Marking a chapter as read gives it no page. Somebody who opens it again is on the page they're on.
    let last = u32::try_from(work.pages).unwrap_or(u32::MAX);
    let Some(page) = work.at.page.or(work.at.done.then_some(last)) else { return Ok(json!({})) };
    let mut said = json!({ "document": book, "timestamp": shelf.read_at(&work).unwrap_or(0) });
    // You haven't read on since an app said this, so it's still that app's place. It leaves out its own.
    if row["page"] == page {
        for name in ["progress", "percentage", "device", "device_id"] {
            said[name] = row[name].clone();
        }
        return Ok(said);
    }
    let all = shown(shelf, &work)?;
    let at =
        if work.at.done && page >= last { all.len() } else { all.iter().position(|n| *n == page).map_or(0, |n| n + 1) };
    if at == 0 {
        return Ok(json!({}));
    }
    said["progress"] = at.to_string().into();
    said["percentage"] = (at as f64 / all.len() as f64).into();
    said["device"] = ME.into();
    said["device_id"] = ME.into();
    Ok(said)
}
/// Writes down where an app says you are. A book that isn't from here gets the same answer, because an app that's told no keeps
/// asking, and sends nothing else until it's heard. So it's only told no while a series waits to be looked at again, which ends
/// by itself, and then it sends the same place once more.
fn moved(shelf: &Shelf, raw: &[u8], app: &App, home: &Path) -> R<Value> {
    let Ok(mut said) = serde_json::from_slice::<Value>(raw) else { return Ok(json!({})) };
    let Some(book) = said["document"].as_str().and_then(sync::book) else { return Ok(json!({})) };
    let done = json!({ "document": book });
    let Some(mut row) = told(shelf, &book)? else { return Ok(done) };
    let Some(work) = work(shelf, &row, app)? else {
        let same = row["same"].as_str().and_then(Print::read);
        let soon = same.map(|same| shelf.app_waits(&same)).transpose()?.unwrap_or(false);
        return if soon {
            Err("a place came while its series was being looked at. The app will send it again".into())
        } else {
            Ok(done)
        };
    };
    let Some(part) = said["percentage"].as_f64().filter(|part| (0.0..=1.0).contains(part)) else { return Ok(done) };
    let Some(progress) = said["progress"].as_str().filter(|text| text.len() <= 20) else { return Ok(done) };
    let (page, end) = place(&shown(shelf, &work)?, progress.parse().ok(), part, work.pages);
    let change = shelf.begin_for(&work)?;
    app.still(shelf, home)?;
    let at = shelf.reads(&work, page, !end)?;
    for name in ["device", "device_id"] {
        let text = name::clean(said[name].as_str().unwrap_or(""));
        said[name] = text.into();
    }
    for name in ["progress", "percentage", "device", "device_id"] {
        row[name] = said[name].take();
    }
    row["page"] = at.page.into();
    shelf.set(&key(&book), &row.to_string())?;
    change.finish()?;
    Ok(done)
}
/// Ferry's page for the app's, and whether it's the end. When KOReader scrolls, the page is the one at the top and the part is
/// up to the lowest one it shows, so they can be a page apart. Further than that, it counts other pages than these, and the
/// part is all there is to go by.
fn place(all: &[u32], page: Option<usize>, part: f64, pages: u64) -> (u32, bool) {
    let last = u32::try_from(pages).unwrap_or(u32::MAX).max(1);
    if part >= 1.0 {
        return (last, true);
    }
    let near = |n: &usize| (*n as f64 - part * all.len() as f64).abs() < 1.5;
    let exact = page.filter(near).and_then(|n| all.get(n.checked_sub(1)?));
    (exact.copied().unwrap_or((part * f64::from(last)).round() as u32).clamp(1, last), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_found_by_its_number_or_by_how_far_it_is() {
        let all = [1, 2, 3, 5, 4, 6, 7];
        assert_eq!(place(&all, Some(4), 4.0 / 7.0, 7), (5, false));
        assert_eq!(place(&all, Some(4), 0.5714, 7), (5, false), "it may be rounded");
        assert_eq!(place(&all, Some(4), 0.7143, 7), (5, false), "it scrolls, and shows some of the next page");
        assert_eq!(place(&all, Some(7), 1.0, 7), (7, true));
        assert_eq!(place(&all, Some(10), 0.5, 7), (4, false), "it counts other pages");
        assert_eq!(place(&all, None, 0.5, 7), (4, false));
        assert_eq!(place(&all, Some(0), 0.0, 7), (1, false));
        assert_eq!(place(&[], Some(1), 0.2, 0), (1, false));
    }
    #[test]
    fn a_file_is_called_what_koreader_calls_it() {
        let at = std::env::temp_dir().join(format!("ferry-kosync-{}", std::process::id()));
        // `printf ferry | md5`, and 5000 bytes, which is a look at 0, at 1024, and at 4096 as far as it goes.
        for (bytes, name) in [(b"ferry".to_vec(), "46171b077997b166bb30cf5494eff2f8".to_string()), {
            let looks = vec![b'a'; 1024 + 1024 + 904];
            (vec![b'a'; 5000], crate::answers::hex(&Md5::digest(&looks)))
        }] {
            std::fs::write(&at, bytes).unwrap();
            assert_eq!(called(&mut File::open(&at).unwrap()).unwrap(), name);
        }
        std::fs::remove_file(at).unwrap();
    }
}
