//! Your shelf in Mihon. Mihon reads from a Komga server already, and keeps your place there, so this answers the part of
//! Komga's words that it uses. What it may see and change is the same as for any other app.
//!
//! Mihon only syncs whole chapters, by number, and says which was the last. So every chapter needs a number, and it has to keep
//! it: see `numbers`.
use crate::{
    R,
    about::Kind,
    answers::hex,
    apps::{self, App},
    chapter::shown,
    given::Body,
    opds::{self, Said, book_of, one},
    share::{JSON, Site},
    shelf::{Chapter, Sees, Series, Shelf, Sift, Sort, Work, filter::Asks},
    size,
    wire::Wire,
};
use ferry_integrations::komga::{Ask, Asked, COOKIE, Key};
use numbers::One;
use serde_json::{Value, json};
use std::{io, net::IpAddr, path::Path};

mod numbers;

/// One screen of a list, and how many series are looked at in one go.
const MOST: usize = 50;
const STEP: usize = 200;
/// Mihon wants a time where Ferry has none to give. It shows nothing for this one.
const NEVER: &str = "1970-01-01T00:00:00Z";
/// Your whole shelf is one library.
const LIBRARY: &str = "ferry";
/// How long the cookie lasts: 400 days, the most that's allowed. Each visit gives a new one.
const LASTS: u32 = 400 * 86_400;

/// Answers an app that showed its password, or the cookie it got for that.
pub(crate) fn serve(
    site: &Site,
    s: &mut impl Wire,
    who: IpAddr,
    kept: &mut Vec<u8>,
    asked: &Asked,
    app: &App,
) -> io::Result<()> {
    let Some(raw) = app.rest(site, s, kept, asked.size).map_err(io::Error::other)? else {
        return opds::reply(s, Ok(None), false, "");
    };
    // Mihon's tracker sends no password. It shares its cookies with the part that does.
    let cookie = match &asked.key {
        Key::Password(password) => format!(
            "set-cookie: {COOKIE}={}; Path={}/api; Max-Age={LASTS}; HttpOnly; SameSite=Strict\r\n",
            apps::token(password),
            opds::PATH
        ),
        Key::Token(_) => String::new(),
    };
    opds::reply(s, said(site, who, &asked.ask, &raw, app), false, &cookie)
}
fn said(site: &Site, who: IpAddr, ask: &Ask, raw: &[u8], app: &App) -> R<Option<Said>> {
    let all = app.private;
    let found = match ask {
        Ask::Libraries => Some(json!([{ "id": LIBRARY, "name": "Ferry" }])),
        Ask::NoWords => Some(json!([])),
        Ask::NoRows => Some(screen(&[], 0, true)),
        Ask::List { page, added } => {
            let page = *page as usize;
            let Some(asks) = filters(raw, all) else { return Ok(json(screen(&[], page, true))) };
            let sort = if *added { Sort::Added } else { Sort::Name };
            Some(site.with(|shelf| list(shelf, Sift { sort, asks, ..Sift::default() }, page, all))?)
        }
        Ask::Series { place } => {
            site.with(|shelf| one(shelf, place, all)?.map(|series| about(shelf, &series)).transpose())?
        }
        Ask::Chapters { place } => site.with(|shelf| {
            let Some(series) = one(shelf, place, all)? else { return Ok(None) };
            let rows: Vec<Value> = chapters(shelf, &series)?.iter().flat_map(|row| row.books(&series)).collect();
            Ok(Some(screen(&rows, 0, true)))
        })?,
        Ask::Pages { book } => site.with(|shelf| pages(shelf, book, all))?,
        Ask::Progress { place } => site.with(|shelf| progress(shelf, place, all))?,
        Ask::Reached { place } => site.with(|shelf| {
            reached(shelf, place, raw, app, &site.home)?;
            progress(shelf, place, all)
        })?,
        Ask::Cover { place } => return opds::cover(site, who, place, app, false),
        Ask::Page { book, page } => return opds::page(site, who, book, (*page as usize).saturating_sub(1), app, false),
    };
    Ok(found.and_then(json))
}
fn json(value: Value) -> Option<Said> {
    Some((Body::Bytes(value.to_string().into_bytes()), JSON.into(), None))
}
/// Some rows, the way Mihon wants a list. It only goes by what's in it and whether there's more.
fn screen(rows: &[Value], page: usize, last: bool) -> Value {
    let all = page.saturating_mul(MOST).saturating_add(rows.len());
    json!({
        "content": rows, "empty": rows.is_empty(), "first": page == 0, "last": last, "number": page,
        "numberOfElements": rows.len(), "size": MOST, "totalElements": all, "totalPages": page + if last { 1 } else { 2 },
    })
}

/// What to look for, in Ferry's own filters. Nothing, if it asks for something Ferry doesn't know of any series, because then
/// none of them fit.
fn filters(raw: &[u8], private: bool) -> Option<Asks> {
    let said: Value = serde_json::from_slice(raw).ok()?;
    let mut only: Vec<&str> = vec![];
    for one in said["condition"]["allOf"].as_array()? {
        if one["deleted"]["operator"] == "isFalse" {
            continue;
        }
        for any in one["anyOf"].as_array()? {
            match any["readStatus"]["value"].as_str() {
                Some("UNREAD") => only.push("new"),
                Some("IN_PROGRESS") => only.push("reading"),
                Some("READ") => only.push("read"),
                _ if any["libraryId"]["value"] == LIBRARY => {}
                _ => return None,
            }
        }
    }
    let mut text = if private { String::new() } else { "-is:private ".into() };
    if !only.is_empty() {
        text += &format!("is:{}", only.join(","));
    }
    let mut asks = Asks::read(&text);
    // What somebody typed is only ever a name. Mihon puts a backslash before anything that isn't a letter.
    asks.words = said["fullTextSearch"].as_str().unwrap_or("").replace('\\', "");
    Some(asks)
}
pub(crate) fn list(shelf: &Shelf, sift: Sift, page: usize, all: bool) -> R<Value> {
    let sift = Sift { sees: Sees::App { private: all }, ..sift };
    let (mut before, mut rows, mut after) = (page.saturating_mul(MOST), vec![], vec![]);
    loop {
        let (some, next) = shelf.sifted(&sift, &after, STEP)?;
        for series in some {
            if series.saved == 0 || !shelf.app_sees(&series, all)? {
                continue;
            }
            if before > 0 {
                before -= 1;
            } else if rows.len() == MOST {
                return Ok(screen(&rows, page, false));
            } else {
                rows.push(about(shelf, &series)?);
            }
        }
        match next {
            Some(next) => after = next,
            None => return Ok(screen(&rows, page, true)),
        }
    }
}
fn about(shelf: &Shelf, series: &Series) -> R<Value> {
    let names = shelf.called(series)?;
    let of = |kind| names.iter().filter(move |(one, _)| *one == kind).map(|(_, name)| name);
    let people: Vec<Value> = of(Kind::Person).take(3).map(|name| json!({ "name": name, "role": "writer" })).collect();
    let (title, left) = (series.display(), series.chapters.saturating_sub(series.done));
    Ok(json!({
        "id": hex(&series.place), "libraryId": LIBRARY, "name": title,
        "created": null, "lastModified": null, "fileLastModified": NEVER,
        "booksCount": series.chapters, "booksReadCount": series.done, "booksUnreadCount": left, "booksInProgressCount": 0,
        "metadata": {
            // Ferry doesn't know whether there'll be more, and Mihon says so for a word it doesn't know.
            "status": "UNKNOWN", "created": null, "lastModified": null, "title": title, "titleSort": title,
            "summary": series.blurb, "summaryLock": false, "readingDirection": "", "readingDirectionLock": false,
            "publisher": "", "publisherLock": false, "ageRating": null, "ageRatingLock": false, "language": "",
            "languageLock": false, "genres": [], "genresLock": false, "tags": of(Kind::Tag).collect::<Vec<_>>(),
            "tagsLock": false,
        },
        "booksMetadata": {
            "authors": people, "tags": [], "releaseDate": null, "summary": "", "summaryNumber": "",
            "created": NEVER, "lastModified": NEVER,
        },
    }))
}

/// How Mihon says that a chapter has no number. It never syncs one of those.
const NONE: f64 = -2.0;
/// A chapter that Mihon can open, and its number there in thousandths.
struct Row {
    number: Option<u32>,
    chapter: Chapter,
}
fn opens(work: &Work) -> bool {
    work.here() && work.same().is_some() && work.cover.is_some()
}
impl Row {
    fn number(&self) -> f64 {
        self.number.map_or(NONE, |number| f64::from(number) / 1000.0)
    }
    fn books<'a>(&'a self, series: &'a Series) -> impl Iterator<Item = Value> + 'a {
        editions(&self.chapter).filter_map(|work| Some(self.book(series, work, &work.same()?.to_string())))
    }
    fn book(&self, series: &Series, work: &Work, same: &str) -> Value {
        let title = opds::called(work);
        // Mihon shows who translated it, so two editions can be told apart.
        let makers = (!work.maker.is_empty()).then(|| json!({ "name": work.maker, "role": "translator" }));
        let date = (work.date.len() == 10).then_some(&work.date);
        json!({
            "id": same, "seriesId": hex(&series.place), "seriesTitle": series.display(), "name": title,
            "number": self.number(), "created": null, "lastModified": null, "fileLastModified": NEVER,
            "sizeBytes": work.bytes, "size": size(work.bytes),
            "media": {
                "status": "READY", "mediaType": "application/zip", "pagesCount": work.pages, "mediaProfile": "DIVINA",
                "epubDivinaCompatible": false,
            },
            "metadata": {
                "title": title, "titleLock": false, "summary": "", "summaryLock": false, "number": self.number.map_or(String::new(), shown),
                "numberLock": false, "numberSort": self.number(), "numberSortLock": false, "releaseDate": date,
                "releaseDateLock": false, "authors": makers.as_slice(), "authorsLock": false, "tags": [],
                "tagsLock": false,
            },
        })
    }
}
/// The chapters Mihon can open, in the order of the shelf, without their numbers.
fn opened(shelf: &Shelf, series: &Series) -> R<(Vec<Chapter>, Vec<One>)> {
    let (mut all, mut after) = (vec![], vec![]);
    loop {
        let some = shelf.chapters_in(&series.place, &after, STEP)?;
        let more = some.len() == STEP;
        if let Some(last) = some.last() {
            after.clone_from(&last.spot);
        }
        all.extend(some);
        if !more {
            break;
        }
    }
    all.retain(|chapter| editions(chapter).next().is_some());
    let prints = |chapter| editions(chapter).filter_map(Work::same).map(|same| same.to_string()).collect();
    let ones = all.iter().map(|chapter| One { own: chapter.work.number, prints: prints(chapter) }).collect();
    Ok((all, ones))
}
/// The one you'd open, then the other editions.
fn editions(chapter: &Chapter) -> impl Iterator<Item = &Work> {
    std::iter::once(&chapter.work).chain(&chapter.others).filter(|work| opens(work))
}
fn chapters(shelf: &Shelf, series: &Series) -> R<Vec<Row>> {
    let (mut all, mut ones) = opened(shelf, series)?;
    let mut known = numbers::read(shelf, series)?;
    if numbers::give(&mut known, &ones) {
        // Somebody else may have asked or changed something since, so look again when nobody can. A number that isn't written
        // down is never given out.
        let change = shelf.begin()?;
        (all, ones) = opened(shelf, series)?;
        known = numbers::read(shelf, series)?;
        if numbers::give(&mut known, &ones) {
            numbers::write(shelf, series, &known)?;
        }
        change.finish()?;
    }
    let rows = numbers::told(&known, &ones).into_iter().zip(all);
    Ok(rows.map(|(number, chapter)| Row { number, chapter }).collect())
}
fn pages(shelf: &Shelf, book: &str, all: bool) -> R<Option<Value>> {
    let Some(work) = book_of(shelf, book, all)? else { return Ok(None) };
    let page = |(n, (_, page)): (u32, (u32, crate::shelf::Found))| json!({ "number": n, "fileName": n.to_string(), "mediaType": page.kind.picture().map(ferry_core::Picture::mime) });
    Ok(Some((1..).zip(shelf.pictures(&work)?).map(page).collect()))
}

/// How far you've read without a gap. That's what Mihon marks as read.
fn progress(shelf: &Shelf, place: &str, all: bool) -> R<Option<Value>> {
    let Some(series) = one(shelf, place, all)? else { return Ok(None) };
    let rows = chapters(shelf, &series)?;
    let (done, begun) = (
        rows.iter().filter(|row| row.chapter.done).count(),
        rows.iter().filter(|row| !row.chapter.done && row.chapter.work.at.page.is_some()).count(),
    );
    let (last, most) = numbers::far(rows.iter().map(|row| (row.number, row.chapter.done)));
    let number = |number: Option<u32>| number.map_or(0.0, |number| f64::from(number) / 1000.0);
    Ok(Some(json!({
        "booksCount": rows.len(), "booksReadCount": done, "booksUnreadCount": rows.len() - done - begun,
        "booksInProgressCount": begun, "lastReadContinuousNumberSort": number(last),
        "maxNumberSort": number(most),
    })))
}
/// Finishes everything up to the last chapter Mihon says you finished, as far as it's sure what that means. It never marks
/// anything unread, and gives out no numbers.
fn reached(shelf: &Shelf, place: &str, raw: &[u8], app: &App, home: &Path) -> R<()> {
    let said: Value = serde_json::from_slice(raw)?;
    let Some(series) = one(shelf, place, app.private)? else { return Ok(()) };
    let Some(last) = said["lastBookNumberSortRead"].as_f64().filter(|n| *n > 0.0) else { return Ok(()) };
    shelf.finish(|| {
        app.still(shelf, home)?;
        let (all, ones) = opened(shelf, &series)?;
        let meant = numbers::meant(&numbers::read(shelf, &series)?, &ones, last);
        let finish = |(at, chapter): (usize, Chapter)| {
            let (_, edition) = meant.iter().find(|(it, _)| *it == at && !chapter.done)?;
            std::iter::once(chapter.work).chain(chapter.others).filter(opens).nth(*edition)
        };
        Ok(all.into_iter().enumerate().filter_map(finish).collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_mihon_looks_for_is_looked_for_or_finds_nothing() {
        let text = |more: &str, words: &str| {
            let raw = format!(
                r#"{{"condition":{{"allOf":[{{"deleted":{{"operator":"isFalse"}}}}{more}]}},"fullTextSearch":{words}}}"#
            );
            filters(raw.as_bytes(), false).map(|asks| {
                (asks.all.iter().map(super::super::shelf::filter::Filter::text).collect::<Vec<_>>(), asks.words)
            })
        };
        let found =
            |all: &[&str], words: &str| Some((all.iter().map(ToString::to_string).collect::<Vec<_>>(), words.into()));
        let any =
            |one: &str, value: &str| format!(r#",{{"anyOf":[{{"{one}":{{"operator":"is","value":"{value}"}}}}]}}"#);
        assert_eq!(text("", "null"), found(&["-is:private"], ""));
        assert_eq!(text(&any("readStatus", "READ"), "null"), found(&["-is:private", "is:read"], ""));
        assert_eq!(text(&any("libraryId", LIBRARY), r#""low tide""#), found(&["-is:private"], "low tide"));
        assert_eq!(
            text("", r#""tag\\:x \\-is\\:private""#),
            found(&["-is:private"], "tag:x -is:private"),
            "only a name"
        );
        assert_eq!(text(&any("seriesStatus", "ENDED"), "null"), None);
        assert_eq!(text(&any("libraryId", "x"), "null"), None);
        assert_eq!(filters(b"{}", false), None);
        assert_eq!(filters(b"[", false), None);
    }
}
