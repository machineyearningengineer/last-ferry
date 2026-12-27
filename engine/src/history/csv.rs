//! Match named columns, then read one CSV record at a time from the bounded, optionally unzipped file.
//! Quoted fields may contain commas, doubled quotes and line breaks. Reviews stay in the file.
use super::row::{Found, Row, score, state};
use crate::{R, action::Answer};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

const FIELDS: [&str; 10] = ["title", "kind", "state", "upto", "began", "ended", "score", "stars", "link", "note"];
const COLUMNS: usize = 80;
const RECORD: usize = 1 << 20;
const LARGE: &str = "A CSV row is too long. Use up to 80 columns and 1 MiB per row";
const QUOTES: &str = "Check the quotation marks in the CSV file";

fn record(rest: &mut &str) -> R<Option<Vec<String>>> {
    *rest = rest.trim_start_matches(['\r', '\n']);
    if rest.is_empty() {
        return Ok(None);
    }
    let start = rest.len();
    let mut fields = vec![];
    loop {
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('"') {
            *rest = after;
            loop {
                let end = rest.find('"').ok_or(QUOTES)?;
                if start - rest.len() + end > RECORD {
                    return Err(LARGE.into());
                }
                value.push_str(&rest[..end]);
                *rest = &rest[end + 1..];
                let Some(after) = rest.strip_prefix('"') else { break };
                value.push('"');
                *rest = after;
            }
        } else {
            let end = rest.find([',', '\r', '\n', '"']).unwrap_or(rest.len());
            if start - rest.len() + end > RECORD {
                return Err(LARGE.into());
            }
            value.push_str(&rest[..end]);
            *rest = &rest[end..];
        }
        if fields.len() >= COLUMNS || start - rest.len() > RECORD {
            return Err(LARGE.into());
        }
        fields.push(value);
        match rest.as_bytes().first() {
            Some(b',') => *rest = &rest[1..],
            None | Some(b'\r' | b'\n') => return Ok(Some(fields)),
            _ => return Err(QUOTES.into()),
        }
    }
}

fn plain(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}
fn field(name: &str) -> &'static str {
    match name {
        "title" | "name" | "booktitle" | "seriestitle" | "movietitle" => "title",
        "kind" | "type" | "mediatype" | "format" => "kind",
        "state" | "status" | "readingstatus" | "exclusiveshelf" => "state",
        "upto" | "progress" | "chapter" | "chaptersread" | "episodeswatched" | "lastchapter" => "upto",
        "began" | "started" | "datestarted" | "startdate" => "began",
        "ended" | "finished" | "dateread" | "datefinished" | "finisheddate" | "watcheddate" => "ended",
        "myrating" | "stars" | "rating" | "rating5" => "stars",
        "score" | "score100" => "score",
        "link" | "externalid" => "link",
        "note" | "notes" | "review" | "myreview" => "note",
        _ => "",
    }
}

struct Columns {
    names: Vec<String>,
    at: BTreeMap<String, usize>,
    from: &'static str,
    want: bool,
}
impl Columns {
    fn new(names: Vec<String>, file: &Path, custom: Option<&str>) -> R<Self> {
        let names: Vec<_> = names.into_iter().map(|n| n.trim().to_owned()).collect();
        let mut at = BTreeMap::new();
        for (i, name) in names.iter().enumerate() {
            if name.is_empty() || name.len() > 160 || name.contains(char::is_control) || names[..i].contains(name) {
                return Err("Give each CSV column a short, different name".into());
            }
            let key = plain(name);
            let label = match key.as_str() {
                "bookid" => "book",
                "letterboxduri" => "film",
                "date" => "date",
                _ => field(&key),
            };
            if !label.is_empty() {
                at.entry(label.to_owned()).or_insert(i);
            }
        }
        let from = if at.contains_key("film") {
            "Letterboxd"
        } else if at.contains_key("book")
            && names.iter().any(|s| matches!(plain(s).as_str(), "exclusiveshelf" | "myrating"))
        {
            "Goodreads"
        } else {
            "CSV"
        };
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let want = from == "Letterboxd" && stem == "watchlist";
        if from == "Letterboxd"
            && stem == "watched"
            && let Some(&date) = at.get("date")
        {
            at.entry("ended".into()).or_insert(date);
        }
        if let Some(custom) = custom {
            let map: BTreeMap<String, String> = serde_json::from_str(custom)
                .map_err(|_| "Give columns as a JSON object of field names and CSV headings")?;
            for (key, name) in map {
                if !FIELDS.contains(&key.as_str()) {
                    return Err(format!("Unknown CSV field: {key}").into());
                }
                if name.is_empty() {
                    at.remove(&key);
                } else {
                    let i =
                        names.iter().position(|n| *n == name).ok_or_else(|| format!("No CSV column called {name}"))?;
                    at.insert(key, i);
                }
            }
        }
        Ok(Self { names, at, from, want })
    }
    fn row(&self, values: &[String]) -> Row {
        let get = |k: &str| self.at.get(k).and_then(|&i| values.get(i)).map_or("", |v| v.trim());
        let (book, film) = (self.from == "Goodreads", self.from == "Letterboxd");
        let kind = match get("kind").to_ascii_lowercase().as_str() {
            "" if book => "book".to_owned(),
            "" if film => "film".to_owned(),
            "" | "manga" | "manhwa" | "comics" => "comic".to_owned(),
            "movie" => "film".to_owned(),
            "anime" | "tv" => "show".to_owned(),
            other => other.to_owned(),
        };
        let ended = get("ended").replace('/', "-");
        let original = get("state");
        let state = match plain(original).as_str() {
            "want" | "toread" | "wanttoread" | "watchlist" => "want",
            "currentlyreading" | "inprogress" => "reading",
            "dnf" | "didnotfinish" => "dropped",
            "" if self.want => "want",
            "" if film || crate::entry::date(&ended).is_ok_and(|d| !d.is_empty()) => "finished",
            _ if state(original).is_empty() => original,
            _ => state(original),
        };
        let mut links = vec![];
        if book && !get("book").is_empty() && get("book").bytes().all(|b| b.is_ascii_digit()) {
            links.push(format!("goodreads:{}", get("book")));
        }
        if film {
            let uri = get("film");
            let id = uri.strip_prefix("https://boxd.it/").or_else(|| uri.strip_prefix("https://letterboxd.com/film/"));
            if let Some(id) = id
                .map(|id| id.trim_end_matches('/'))
                .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            {
                links.push(format!("letterboxd:{id}"));
            }
        }
        if !get("link").is_empty() {
            links.push(get("link").to_owned());
        }
        let (rating, scale) = if get("score").is_empty() { (get("stars"), 5.0) } else { (get("score"), 100.0) };
        let value = rating.parse().unwrap_or(f64::NAN);
        Row {
            title: get("title").into(),
            kind,
            state: state.into(),
            links,
            upto: get("upto").into(),
            began: get("began").replace('/', "-"),
            ended,
            scored: !rating.is_empty() && value != 0.0,
            score: score(value, scale),
            partial: false,
            noted: !get("note").is_empty(),
        }
    }
}

pub(super) fn headings(raw: &[u8], file: &Path) -> R<Answer> {
    let mut text = words(raw)?;
    let columns = Columns::new(record(&mut text)?.ok_or("That CSV file is empty")?, file, None)?;
    let fields: BTreeMap<_, _> =
        FIELDS.into_iter().map(|k| (k, columns.at.get(k).map_or("", |&i| columns.names[i].as_str()))).collect();
    let data = json!({"headers": columns.names, "fields": fields});
    let mut lines = vec![columns.names.join(", ")];
    lines.extend(fields.iter().filter(|(_, name)| !name.is_empty()).map(|(key, name)| format!("{key} ← {name}")));
    Ok(Answer::new(data, lines.join("\n")))
}
fn words(raw: &[u8]) -> R<&str> {
    if raw.len() > super::WORDS {
        return Err("A CSV list can be up to 64 MiB".into());
    }
    Ok(std::str::from_utf8(raw).map_err(|_| "Save the CSV as UTF-8")?.trim_start_matches('\u{feff}'))
}
pub(super) fn read(raw: &[u8], file: &Path, custom: Option<&str>) -> R<Option<Found>> {
    let explicit = custom.is_some() || file.extension().is_some_and(|s| s.eq_ignore_ascii_case("csv"));
    if !explicit && !raw.split(|b| *b == b'\n').next().is_some_and(|line| line.contains(&b',')) {
        return Ok(None);
    }
    let mut text = match words(raw) {
        Ok(text) => text,
        Err(_) if !explicit => return Ok(None),
        Err(e) => return Err(e),
    };
    let names = match record(&mut text) {
        Ok(Some(names)) => names,
        _ if !explicit => return Ok(None),
        Err(e) => return Err(e),
        Ok(None) => return Err("That CSV file is empty".into()),
    };
    if !explicit && !names.iter().any(|n| field(&plain(n)) == "title") {
        return Ok(None);
    }
    let columns = Columns::new(names, file, custom)?;
    let title = *columns.at.get("title").ok_or("Choose a CSV column for the title")?;
    let mut found = Found { from: columns.from.to_owned(), ..Found::default() };
    while let Some(values) = record(&mut text)? {
        if values.len() != columns.names.len() {
            found.leave(
                values.get(title).map_or("", String::as_str),
                "The row has a different number of columns".into(),
            )?;
        } else {
            found.push(columns.row(&values))?;
        }
    }
    Ok(Some(found))
}
