//! What you've asked to keep from a server and isn't all here yet, so nobody has to wait for it. It's written down beside
//! Ferry's key, and what's here is always looked up in the folder. So a pulled plug loses nothing but the comic it was on.
//!
//! Trouble on the way is tried again later. A server that doesn't let you in is left alone until you connect it again.
use crate::{
    R,
    action::{Answer, Asked},
    answers::{hex, many, unhex},
    disk,
    servers::{Server, Spot},
    shelf::Shelf,
};
use ferry_core::{Print, name};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

mod live;
mod run;
pub(crate) use live::landed;
pub(crate) use run::carry_on;

const KIND: &str = "keeping";

/// Everything asked for in one folder. Each row is an object with these:
/// `id`, `at` and `book` as they were asked for, `server` and `from` (its id and its name), `title`,
/// `now` (the comic that's arriving), `place` (where they go, once that's known), `have`, `all`, `paused`,
/// `why` (what's wrong), `shut` (the server doesn't let you in), `over` (nothing more will come), `odd` (what was left out),
/// `bad` (what went wrong last time, so it goes last), `skip` (what you stopped, out of a series that goes on) and `missing` (how often each thing wasn't there).
struct Jobs {
    at: PathBuf,
}
impl Jobs {
    fn of(home: &Path, shelf: &Shelf) -> Jobs {
        Jobs { at: home.join(shelf.folder()).with_added_extension(KIND) }
    }
    fn all(&self) -> R<Vec<Value>> {
        disk::saved(&self.at, "download queue", |row| {
            ["id", "at", "server", "from", "title"].iter().all(|field| row[*field].is_string())
        })
    }
    fn change<T>(&self, how: impl FnOnce(&mut Vec<Value>) -> T) -> R<T> {
        let odd = "there's no folder to remember it in";
        let (home, name) = (self.at.parent().ok_or(odd)?, self.at.file_name().and_then(|n| n.to_str()).ok_or(odd)?);
        let _turn = disk::turn(home, name)?;
        let was = self.all()?;
        let mut rows = was.clone();
        let said = how(&mut rows);
        if rows.is_empty() && !was.is_empty() {
            fs::remove_file(&self.at)?;
        } else if rows != was {
            disk::secret(&self.at, &serde_json::to_vec(&rows)?)?;
        }
        Ok(said)
    }
    /// Changes one that's still wanted. If you've dropped it meanwhile, it stays dropped.
    fn tell(&self, id: &str, what: Value) -> R<()> {
        self.change(|rows| {
            if let Some(row) = rows.iter_mut().find(|row| row["id"] == id) {
                for (name, value) in what.as_object().into_iter().flatten() {
                    row[name] = value.clone();
                }
            }
        })
    }
    fn wants(&self, id: &str) -> bool {
        self.all().is_ok_and(|rows| rows.iter().any(|row| row["id"] == id && waits(row)))
    }
    /// Whether you stopped this one, out of a series that goes on.
    fn skips(&self, id: &str, keep: &str) -> bool {
        self.all().is_ok_and(|rows| rows.iter().any(|row| row["id"] == id && skips(row, keep)))
    }
}
/// Whether there's something to do for it.
fn waits(row: &Value) -> bool {
    ["paused", "shut", "over"].iter().all(|no| row[no] != true)
}
fn is(row: &Value, id: &str) -> bool {
    row["id"] == id || row["place"] == id || live::group(row) == id
}
fn skipped(row: &Value) -> &[Value] {
    row["skip"].as_array().map_or(&[], Vec::as_slice)
}
fn skips(row: &Value, keep: &str) -> bool {
    skipped(row).iter().any(|one| one == keep)
}

/// What it's known by while it's on its way, so an app can tell it's the one you're looking at.
pub(crate) fn called(at: &str, book: Option<&str>) -> String {
    let id = Print::of(format!("{at}\n{}", book.unwrap_or("")).as_bytes()).to_string();
    format!("keep-{}", id.chars().take(12).collect::<String>())
}
/// Remembers it, and leaves the rest to whoever carries on.
pub(crate) fn ask(a: &Asked, server: &Server, spot: &Spot, book: Option<&str>) -> R<Answer> {
    fs::create_dir_all(a.folder)?;
    let (shelf, at) = (a.shelf()?, a.text("at").unwrap_or(""));
    let id = called(at, book);
    let row = json!({
        "id": id, "at": at, "book": book, "server": server.id, "from": server.name, "title": spot.title(), "have": 0, "all": 0
    });
    disk::make(a.home)?;
    Jobs::of(a.home, &shelf).change(|rows| {
        // You want it after all.
        for row in rows.iter_mut().filter(|row| skips(row, &id)) {
            row["skip"] = skipped(row).iter().filter(|one| **one != id.as_str()).cloned().collect();
        }
        // Asking again for one that's on its way only wakes it up.
        match rows.iter_mut().find(|row| row["id"] == id.as_str() && row["over"] != true) {
            Some(was) => {
                open(was);
                was["skip"] = Value::Null;
            }
            None => {
                rows.retain(|row| row["id"] != id.as_str());
                rows.push(row);
            }
        }
    })?;
    let text = format!("Ready to keep {} from {}. `ferry resume` starts", spot.title(), server.name);
    Ok(Answer::new(json!({ "server": server.name, "id": id }), text))
}
fn open(row: &mut Value) {
    for name in ["paused", "shut", "why"] {
        row[name] = Value::Null;
    }
}
/// How many aren't all here yet.
pub(crate) fn left(home: &Path, shelf: &Shelf) -> R<usize> {
    Ok(Jobs::of(home, shelf).all()?.iter().filter(|row| row["over"] != true).count())
}
/// Whether trying again would do something.
pub(crate) fn more(home: &Path, shelf: &Shelf) -> bool {
    Jobs::of(home, shelf).all().is_ok_and(|rows| rows.iter().any(waits))
}
/// Pauses one of them, or all. `off` carries on again.
pub(crate) fn hold(home: &Path, shelf: &Shelf, id: Option<&str>, off: bool) -> R<usize> {
    Jobs::of(home, shelf).change(|rows| {
        let mine = rows.iter_mut().filter(|row| row["over"] != true && id.is_none_or(|id| is(row, id)));
        mine.map(|row| if off { open(row) } else { row["paused"] = true.into() }).count()
    })
}
/// Stops keeping it. What's here stays.
pub(crate) fn forget(home: &Path, shelf: &Shelf, id: &str) -> R<usize> {
    Jobs::of(home, shelf).change(|rows| {
        let before = rows.len();
        rows.retain(|row| !is(row, id));
        before - rows.len()
    })
}
/// Leaves one comic out of a series that goes on. If that was the last of it, there's nothing left to wait for.
pub(crate) fn skip(home: &Path, shelf: &Shelf, series: &str, keep: &str) -> R<usize> {
    Jobs::of(home, shelf).change(|rows| {
        let Some(at) = rows.iter().position(|row| row["id"] == series && row["over"] != true && !skips(row, keep))
        else {
            return 0;
        };
        let row = &mut rows[at];
        let mut all = skipped(row).to_vec();
        all.push(keep.into());
        let left = row["all"].as_u64().unwrap_or(0).saturating_sub(all.len() as u64);
        let done = row["all"].as_u64().is_some_and(|n| n > 0) && left <= row["have"].as_u64().unwrap_or(0);
        row["skip"] = all.into();
        if done && row["odd"].as_array().is_none_or(Vec::is_empty) {
            rows.remove(at);
        }
        1
    })
}
/// The same for everything on its way to this series, even if none of it is there yet.
pub(crate) fn forget_series(home: &Path, shelf: &Shelf, id: &str) -> R<usize> {
    let all = Jobs::of(home, shelf).all()?;
    let mine = all.iter().filter(|row| is(row, id) || goes(shelf, row).is_some_and(|at| hex(&at) == id));
    let mine: HashSet<_> = mine.map(|row| row["id"].to_string()).collect();
    Jobs::of(home, shelf).change(|rows| {
        let before = rows.len();
        rows.retain(|row| !mine.contains(&row["id"].to_string()));
        before - rows.len()
    })
}
/// Where a series from a server would go.
fn goes(shelf: &Shelf, row: &Value) -> Option<Vec<u8>> {
    let word = |name: &str| row[name].as_str();
    shelf.place_from(&format!("{} {}", word("server")?, word("from")?), &name::clean(word("title")?)).ok()
}
/// Changes what was asked for in every folder.
fn everywhere(home: &Path, how: impl Fn(&mut Vec<Value>)) -> R<()> {
    for entry in fs::read_dir(home)? {
        let at = entry?.path();
        if at.extension().is_some_and(|x| x == KIND) {
            Jobs { at }.change(&how)?;
        }
    }
    Ok(())
}
/// Nothing more comes from a server you've dropped.
pub(crate) fn leave(home: &Path, server: &str) -> R<()> {
    everywhere(home, |rows| rows.retain(|row| row["server"] != server))
}
/// It may let you in now.
pub(crate) fn again(home: &Path, server: &str) -> R<()> {
    everywhere(home, |rows| rows.iter_mut().filter(|row| row["server"] == server && row["shut"] == true).for_each(open))
}

/// What to show for each. One that's shut out waits for you, as if you'd paused it. It's counted in comics, because nobody
/// knows how many pages are in one that isn't here.
pub(crate) fn rows(home: &Path, shelf: &Shelf) -> R<Vec<Value>> {
    let row = |row: Value| {
        let place = row["place"].as_str();
        let series = place.and_then(unhex).map(|at| shelf.series_at(&at)).transpose()?.flatten();
        let cover = series.as_ref().and_then(|s| s.cover).map(|p| p.to_string());
        let (now, part) = live::now(row["id"].as_str().unwrap_or(""));
        let odd = row["odd"].as_array().into_iter().flatten().map(|one| &one["keep"]).filter(|keep| keep.is_string());
        let left: Vec<_> = skipped(&row).iter().chain(odd).collect();
        let comics = row["all"].as_u64().unwrap_or(0).saturating_sub(skipped(&row).len() as u64);
        Ok(json!({
            "group": live::group(&row), "whole": row["book"].is_null(), "now": now, "part": part, "left": left,
            "id": row["id"], "place": series.is_some().then_some(place), "from": row["from"],
            "series": row["title"], "title": row["title"], "label": row["now"], "after": 0, "cover": cover,
            "release": series.as_ref().and_then(|s| s.first).map(|p| p.to_string()),
            "missing": series.as_ref().map_or(0, |s| s.missing),
            "here": series.as_ref().map_or(0, |s| s.saved), "chapters": series.as_ref().map_or(0, |s| s.chapters),
            "read": series.as_ref().map_or(0, |s| s.done), "stuck": row["why"], "have": row["have"], "comics": comics,
            "paused": row["paused"] == true || row["shut"] == true, "over": row["over"] == true, "refused": row["odd"].as_array().unwrap_or(&vec![])
        }))
    };
    Jobs::of(home, shelf).all()?.into_iter().map(row).collect()
}

/// What went wrong with each, for whoever just waited for them.
pub(crate) fn troubles(home: &Path, shelf: &Shelf) -> R<Vec<String>> {
    let mut all = vec![];
    for row in Jobs::of(home, shelf).all()? {
        let title = row["title"].as_str().unwrap_or("");
        all.extend(row["why"].as_str().map(|why| format!("{title}: {why}")));
        all.extend(refused(&row["odd"]).map(|one| format!("Not kept: {one}")));
    }
    Ok(all)
}
pub(crate) fn refused(all: &Value) -> impl Iterator<Item = String> {
    let all = all.as_array().into_iter().flatten();
    all.map(|one| format!("{}: {}", one["title"].as_str().unwrap_or(""), one["why"].as_str().unwrap_or("")))
}
/// `3 of 12 comics`, or that nobody has counted them yet.
pub(crate) fn how_far(row: &Value) -> String {
    match row["comics"].as_u64() {
        None | Some(0) => "not started yet".into(),
        Some(all) => format!("{} of {}", row["have"], many(all, "comic")),
    }
}

#[cfg(test)]
mod tests;
