//! Where you are in what you read from a server without keeping it. The shelf only knows chapters it has, so these are in
//! a small file of their own, `online.json`. The Apple apps used to write it themselves, and the file hasn't changed.
//!
//! What's finished, which chapters are one series and where you start again are decided here. A screen only shows it.
use crate::{R, disk};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const FILE: &str = "online.json";
/// The file counts seconds from 2001, as Apple does.
const APPLE: f64 = 978_307_200.0;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct Chapter {
    /// The page of the server's list you know it from.
    at: String,
    page: u64,
    count: u64,
    /// Earlier files didn't say, and then it's whether you reached the last page.
    done: Option<bool>,
    marks: BTreeSet<u64>,
    title: String,
    series: String,
    /// How its first page looked, when nothing else said: down for a strip, ltr for a page.
    looks: String,
    when: f64,
    /// The one after it, and what it's called. Empty if it's the last. Nothing, if nobody has said.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
    #[serde(rename = "nextTitle", skip_serializing_if = "Option::is_none")]
    next_title: Option<String>,
}
impl Default for Chapter {
    fn default() -> Self {
        let none = String::new;
        Self {
            at: none(),
            page: 1,
            count: 0,
            done: None,
            marks: BTreeSet::new(),
            title: none(),
            series: none(),
            looks: none(),
            when: -APPLE,
            next: None,
            next_title: None,
        }
    }
}
impl Chapter {
    fn ended(&self) -> bool {
        self.count > 0 && self.page >= self.count
    }
}
/// The series a page of a server's list belongs to: its first page, and the name you opened it by.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Home {
    at: String,
    title: String,
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Book {
    version: u64,
    /// By `SERVER/BOOK`. The same book can be listed in several places on a server, and it has one place in all of them.
    #[serde(default)]
    chapters: BTreeMap<String, Chapter>,
    /// Which way a series reads, once you've chosen. By `SERVER/SERIES`.
    #[serde(default)]
    ways: BTreeMap<String, String>,
    /// The same, for which pages sit side by side. The core says what to keep here.
    #[serde(default)]
    pairs: BTreeMap<String, String>,
    /// By the page of the list a chapter is on. A long series has several.
    #[serde(default)]
    homes: BTreeMap<String, Home>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    id: Option<String>,
    page: Option<u64>,
    count: Option<u64>,
    way: Option<String>,
    off: Option<bool>,
    title: Option<String>,
    series: Option<String>,
    looks: Option<String>,
    list: Option<bool>,
    done: Option<bool>,
    next: Option<String>,
    next_title: Option<String>,
    home: Option<Home>,
    pairs: Option<String>,
}

/// Does what a screen asked, and writes the file if anything changed. Quitting never loses a page, and a full disk is said.
pub(crate) fn answer(home: &Path, told: &Value) -> R<Value> {
    let told = Told::deserialize(told)?;
    disk::make(home)?;
    let _turn = disk::turn(home, "online")?;
    let (at, was) = (home.join(FILE), read(home)?);
    let mut book = was.clone();
    let said = book.does(told, now())?;
    if book != was {
        disk::secret(&at, &serde_json::to_vec(&book)?)?;
    }
    Ok(said)
}
fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64()) - APPLE
}

enum Found {
    None,
    Book(Box<Book>),
    /// Written by something newer, or damaged.
    Strange,
}
fn open(at: &Path) -> R<Found> {
    let raw = match fs::read(at) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Found::None),
        Err(e) => return Err(format!("I can't read {}: {e}", at.display()).into()),
    };
    let book = serde_json::from_slice::<Book>(&raw).ok().filter(|book| book.version == 1);
    Ok(book.map_or(Found::Strange, |book| Found::Book(Box::new(book.by_book()))))
}
fn read(home: &Path) -> R<Book> {
    let at = home.join(FILE);
    Ok(match open(&at)? {
        Found::Book(book) => *book,
        Found::None => Book::new(),
        Found::Strange => {
            // It's set aside, never written over.
            let aside: PathBuf = disk::free_name(home, "online-old.json");
            fs::rename(&at, aside)?;
            Book::new()
        }
    })
}
/// A server's name is the first part of any page of its lists.
fn server(at: &str) -> Option<&str> {
    at.split('.').find(|s| !s.is_empty())
}
/// Which page of a list it's on, from what a screen opens it by: `online.BOOK.PAGE`, where a page has dots of its own.
fn page_of(release: &str) -> Option<&str> {
    release.strip_prefix("online.")?.split_once('.').map(|(_, page)| page)
}
/// A screen calls it `online/AT/BOOK`, where `AT` is a page of a server's list. Opening a list leaves out the book.
fn parts(id: &str) -> Option<(&str, &str, Option<&str>)> {
    let mut all = id.split('/').filter(|s| !s.is_empty());
    let (Some("online"), Some(at), book, None) = (all.next(), all.next(), all.next(), all.next()) else { return None };
    Some((server(at)?, at, book))
}

impl Book {
    fn new() -> Self {
        let [ways, pairs] = [BTreeMap::new(), BTreeMap::new()];
        Self { version: 1, chapters: BTreeMap::new(), ways, pairs, homes: BTreeMap::new() }
    }
    fn list(&self) -> Value {
        let mut all: Vec<_> = self.chapters.iter().filter(|(_, one)| one.count > 0 && !one.at.is_empty()).collect();
        all.sort_by(|a, b| b.1.when.total_cmp(&a.1.when));
        let row = |(key, one): (&String, &Chapter)| {
            let home = self.homes.get(&one.at);
            let mut row = json!({
                "id": format!("online/{}/{}", one.at, key.rsplit('/').next().unwrap_or_default()),
                "page": one.page, "count": one.count, "done": one.done.unwrap_or(one.ended()), "title": one.title,
                "series": home.map_or(&one.series, |h| &h.title), "when": one.when + APPLE,
                "at": home.map_or("", |h| &h.at),
            });
            for (name, value) in [("next", &one.next), ("nextTitle", &one.next_title)] {
                if let Some(value) = value {
                    row[name] = json!(value);
                }
            }
            row
        };
        Value::Array(all.into_iter().map(row).collect())
    }
    fn does(&mut self, told: Told, now: f64) -> R<Value> {
        if told.list == Some(true) {
            return Ok(self.list());
        }
        let wrong = "That isn't a chapter on a server";
        let (server, at, book) = told.id.as_deref().and_then(parts).ok_or(wrong)?;
        if let Some(home) = told.home {
            self.homes.insert(at.into(), home);
            return Ok(json!(true));
        }
        let id = format!("{server}/{}", book.ok_or(wrong)?);
        let was = self.chapters.get(&id).cloned();
        let mut one = was.clone().unwrap_or_else(|| Chapter { done: Some(false), ..Chapter::default() });
        // It stays with its series when you meet it again somewhere else, such as in a list of what's new.
        if self.homes.contains_key(at) || !self.homes.contains_key(&one.at) {
            one.at = at.into();
        }
        let known = one.at == at;
        if let Some(series) = told.series.filter(|s| known && !s.is_empty()) {
            one.series = series;
        }
        let home = self.homes.get(&one.at).map(|h| h.title.clone()).unwrap_or_default();
        let series = if one.series.is_empty() { home.clone() } else { one.series.clone() };
        let group = if series.is_empty() { id.clone() } else { format!("{server}/{series}") };
        if let Some(way) = told.way {
            if !["auto", "ltr", "rtl", "down"].contains(&way.as_str()) {
                return Err("A chapter reads auto, ltr, rtl or down".into());
            }
            choose(&mut self.ways, group, way, "auto");
            return Ok(json!(true));
        }
        if let Some(pairs) = told.pairs {
            choose(&mut self.pairs, group, pairs, "");
            return Ok(json!(true));
        }
        if let Some(looks) = told.looks {
            one.looks = looks;
            self.chapters.insert(id, one);
            return Ok(json!(true));
        }
        if told.page.map_or(told.off.is_some(), |page| page < 1) {
            return Err("Pages start at 1".into());
        }
        if let (Some(off), Some(page)) = (told.off, told.page) {
            if off {
                one.marks.remove(&page)
            } else {
                one.marks.insert(page)
            };
            let marks = json!(one.marks);
            self.chapters.insert(id, one);
            return Ok(marks);
        }
        if known {
            one.title = told.title.unwrap_or(one.title);
            one.next = told.next.clone().or(one.next);
            one.next_title = told.next_title.or(one.next_title);
        }
        one.count = told.count.unwrap_or(one.count);
        // Said from the list, without opening it. Unread is as if you never had, except for what you marked.
        if let Some(done) = told.done {
            one.done = Some(done);
            one.page = if done { one.count.max(1) } else { 1 };
            one.when = if done { now } else { -APPLE };
            if done || !one.marks.is_empty() {
                self.chapters.insert(id, one);
            } else {
                self.chapters.remove(&id);
            }
            return Ok(json!(true));
        }
        if let Some(page) = told.page {
            (one.page, one.when) = (page, now);
            // The reader reports the last page once the last spread is showing.
            one.done = Some(one.done == Some(true) || one.ended());
            self.chapters.insert(id, one);
            return Ok(json!(true));
        }
        if told.count.is_some() {
            one.when = now;
        }
        if was.as_ref() != Some(&one) {
            // The next one may be on the next page of the list. It's the same series.
            if let Some((next, home)) = told.next.as_deref().filter(|_| known).and_then(page_of).zip(self.homes.get(at))
            {
                let home = home.clone();
                self.homes.entry(next.into()).or_insert(home);
            }
            self.chapters.insert(id, one.clone());
        }
        // One strip is enough to know the series is drawn as strips. One ordinary page isn't, because a strip can open
        // with a cover.
        let near = format!("{server}/");
        let strips = one.looks.is_empty()
            && !series.is_empty()
            && self.chapters.iter().any(|(key, c)| key.starts_with(&near) && c.series == series && c.looks == "down");
        // Somebody who finished it is reading it again.
        let start = if one.page >= one.count { 1 } else { one.page.max(1) };
        Ok(json!({
            "page": start, "marks": one.marks, "way": self.ways.get(&group).map_or("auto", String::as_str),
            "looks": if strips { "down" } else { &one.looks }, "series": home,
            "pairs": self.pairs.get(&group).map_or("", String::as_str),
        }))
    }
    /// Some files keep a chapter once for every list it was opened from, as `online/AT/BOOK`, and a direction by
    /// `online/AT`.
    fn by_book(mut self) -> Self {
        let mut names = BTreeMap::new();
        let mut old: Vec<_> =
            self.chapters.iter().filter(|(key, _)| parts(key).is_some()).map(|(k, c)| (k.clone(), c.clone())).collect();
        old.sort_by(|a, b| a.1.when.total_cmp(&b.1.when));
        for (key, mut one) in old {
            let Some((server, at, Some(book))) = parts(&key) else { continue };
            let id = format!("{server}/{book}");
            self.chapters.remove(&key);
            let other = self.chapters.get(&id);
            // The one you read last says where you are.
            one.at = match other {
                Some(other) if !self.homes.contains_key(at) && self.homes.contains_key(&other.at) => other.at.clone(),
                _ => at.into(),
            };
            one.marks.extend(other.into_iter().flat_map(|o| &o.marks));
            if !one.series.is_empty() {
                names.insert(at.to_owned(), one.series.clone());
            }
            self.chapters.insert(id, one);
        }
        for one in self.chapters.values_mut().filter(|one| one.done.is_none()) {
            one.done = Some(one.ended());
        }
        let homes = &self.homes;
        for all in [&mut self.ways, &mut self.pairs] {
            let old: Vec<_> = all.keys().filter(|key| key.starts_with("online/")).cloned().collect();
            for key in old {
                let (at, value) = (&key["online/".len()..], all.remove(&key).unwrap_or_default());
                if let Some((server, name)) = server(at).zip(names.get(at).or(homes.get(at).map(|h| &h.title))) {
                    all.insert(format!("{server}/{name}"), value);
                }
            }
        }
        self
    }
}
fn choose(all: &mut BTreeMap<String, String>, group: String, choice: String, usual: &str) {
    if choice == usual {
        all.remove(&group);
    } else {
        all.insert(group, choice);
    }
}

#[cfg(test)]
mod tests;
