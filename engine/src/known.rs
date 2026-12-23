//! Whose shelves you've copied from. They're who to ask when a page of yours goes bad. The index can be thrown away, so
//! this is kept beside it, with the newest thing each of them has shown us and which of their keys it was signed with.
use crate::{R, copy::link, line::Place};
use ferry_core::{Print, PublicKey, format::Latest};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

/// Enough for anybody, and it keeps asking all of them quick.
const MOST: usize = 50;
const FILE: &str = "sources.json";

fn rows(home: &Path) -> Vec<Value> {
    let read = || serde_json::from_slice::<Vec<Value>>(&fs::read(home.join(FILE)).ok()?).ok();
    read().unwrap_or_default().into_iter().filter(|s| key(s).is_some()).collect()
}
fn key(row: &Value) -> Option<PublicKey> {
    link(row["link"].as_str()?).ok().map(|place| place.by)
}
/// Their links, the latest first. A file that can't be read is the same as none.
pub(crate) fn all(home: &Path) -> Vec<String> {
    rows(home).iter().filter_map(|s| s["link"].as_str().map(String::from)).collect()
}
/// Everybody to ask, with whoever you chose first. A plain server is asked in the open, so it never hears about something
/// that came over a private line.
pub(crate) fn askable(home: &Path, chosen: Option<Place>) -> Vec<Place> {
    let open = chosen.as_ref().is_some_and(|place| place.plain);
    let known = all(home).into_iter().filter_map(|l| link(&l).ok());
    let mut all: Vec<Place> = chosen.into_iter().chain(known).collect();
    for place in &mut all {
        place.lock = seen(home, place.by).map_or(0, |(lock, _)| lock);
    }
    if !open && all.iter().any(|place| !place.plain) {
        all.retain(|place| !place.plain);
    }
    all
}
/// The newest thing we've seen from this key, so nobody can show us an older one and say it's new.
pub(crate) fn seen(home: &Path, by: PublicKey) -> Option<(u8, Latest)> {
    let row = rows(home).into_iter().find(|s| key(s) == Some(by))?;
    let lock = u8::try_from(row["key"].as_u64().unwrap_or(0)).ok()?;
    Some((lock, Latest { by, number: row["number"].as_u64()?, list: Print::read(row["list"].as_str()?)? }))
}
/// Puts this one first. Somebody with the same key has only moved, so their old address goes.
pub(crate) fn remember(home: &Path, new: &str, (lock, now): &(u8, Latest)) -> R<()> {
    let mut rows = rows(home);
    rows.retain(|s| key(s) != Some(now.by));
    rows.insert(0, json!({ "link": new, "key": lock, "number": now.number, "list": now.list.to_string() }));
    rows.truncate(MOST);
    let part = home.join(format!(".{FILE}-{}", std::process::id()));
    let mut f = fs::File::create(&part)?;
    f.write_all(serde_json::to_string_pretty(&rows)?.as_bytes())?;
    f.sync_all()?;
    Ok(fs::rename(part, home.join(FILE))?)
}
