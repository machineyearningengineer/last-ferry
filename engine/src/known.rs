//! Whose shelves you've copied from. They're who to ask when a page of yours goes bad. The index can be thrown away, so
//! this is kept beside it.
use crate::{R, copy::link};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

/// Enough for anybody, and it keeps asking all of them quick.
const MOST: usize = 50;
const FILE: &str = "sources.json";

/// Their links, the latest first. A file that can't be read is the same as none.
pub(crate) fn all(home: &Path) -> Vec<String> {
    let read = || serde_json::from_slice::<Value>(&fs::read(home.join(FILE)).ok()?).ok();
    let row = |s: &Value| s["link"].as_str().filter(|l| link(l).is_ok()).map(String::from);
    read().and_then(|v| Some(v.as_array()?.iter().filter_map(row).collect())).unwrap_or_default()
}
/// Puts this one first. Somebody with the same key has only moved, so their old address goes.
pub(crate) fn remember(home: &Path, new: &str) -> R<()> {
    let key = |l: &str| link(l).ok().map(|(_, key)| key);
    let mut links = all(home);
    links.retain(|l| key(l) != key(new));
    links.insert(0, new.into());
    links.truncate(MOST);
    let rows: Vec<Value> = links.iter().map(|l| json!({ "link": l })).collect();
    let part = home.join(format!(".{FILE}-{}", std::process::id()));
    let mut f = fs::File::create(&part)?;
    f.write_all(serde_json::to_string_pretty(&rows)?.as_bytes())?;
    f.sync_all()?;
    Ok(fs::rename(part, home.join(FILE))?)
}
