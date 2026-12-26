//! One change, including its undo. Only the fields that actually changed go back.
//! Remember the private tag override as well as its spelling. A tag that came from the file belongs to it again.
use super::{Rating, Shelf, TAG, tag};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::many,
    liking::selected,
};
use ferry_core::Print;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(crate) const BATCH: Action = Action {
    name: "batch",
    says: "Tag or rate several series together. A blank field leaves each one as it is. The answer gives one undo for the whole change",
    needs: &[
        may("series", Kind::Text, "Series ids separated by commas"),
        may("pile", Kind::Text, "Instead of ids, all the series here from one pile"),
        may("tag", Kind::Text, "One or more tags separated by commas"),
        may("off", Kind::Yes, "Take these tags off instead of adding them"),
        may("as", Kind::Text, "Give unrated series this rating. loved, liked or no"),
        may("replace", Kind::Yes, "Replace existing ratings too"),
        may("undo", Kind::Text, "The undo from the latest batch. Give this alone"),
    ],
    does: Does::Changes,
    run: batch,
};

// Scoped to this shelf in this index. Never part of a signed shelf or a message to another device.
const LAST: &str = "last batch";
const CHANGED: &str = "Something you edited changed again. Nothing was undone";
#[derive(Serialize, Deserialize)]
struct Saved {
    place: Vec<u8>,
    first: Option<Print>,
    fields: Vec<Field>,
}
#[derive(Serialize, Deserialize)]
struct Field {
    what: String,
    spot: i64,
    before: String,
    after: (i64, String),
}

fn batch(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let change = shelf.begin()?;
    let (n, token, verb) = if let Some(undo) = a.text("undo") {
        if a.told.len() != 1 {
            return Err("Give undo on its own".into());
        }
        (restore(&shelf, undo)?, String::new(), "Restored")
    } else {
        let edits = apply(a, &shelf)?;
        let mut token = String::new();
        if !edits.is_empty() {
            let raw = serde_json::to_string(&edits)?;
            token = Print::of(raw.as_bytes()).to_string();
            shelf.set(LAST, &raw)?;
        }
        (edits.len(), token, "Updated")
    };
    change.finish()?;
    let text = if n == 0 { "Nothing changed".into() } else { format!("{verb} {}", many(n as u64, "comic")) };
    Ok(Answer::new(json!({"changed":n,"undo":token,"says":text}), text))
}

fn apply(a: &Asked, shelf: &Shelf) -> R<Vec<Saved>> {
    let words = a.text("tag").unwrap_or("").split(',').filter(|word| !word.trim().is_empty());
    let tags: Vec<_> = words.map(tag).collect::<Option<_>>().ok_or("Give tags of up to 60 letters each")?;
    let rating = match a.text("as").map(str::trim).unwrap_or_default() {
        "" => None,
        name => Some(Rating::read(name).ok_or("Choose loved, liked or no")?),
    };
    if tags.is_empty() && rating.is_none() {
        return Err("Give a tag or a rating".into());
    }
    if tags.len() > 20 {
        return Err("Give up to 20 tags at a time".into());
    }
    let mut edits = vec![];
    for series in selected(a, shelf)? {
        let before = shelf.told_of(series.id)?;
        let mut changed = false;
        for name in &tags {
            changed |= shelf.tag(&series, name, a.yes("off"))?;
        }
        if rating.is_some() && rating != series.rating && (series.rating.is_none() || a.yes("replace")) {
            shelf.rate(&series, rating)?;
            changed = true;
        }
        if !changed {
            continue;
        }
        let mut fields = vec![];
        for (key, after) in shelf.told_of(series.id)? {
            let old = before.get(&key);
            if !matches!(key.0.as_str(), TAG | "rating") || old == Some(&after) {
                continue;
            }
            fields.push(Field {
                what: key.0,
                spot: key.1,
                before: old.map(|(_, value)| value.clone()).unwrap_or_default(),
                after,
            });
        }
        if !fields.is_empty() {
            let first = shelf.series_at(&series.place)?.ok_or(CHANGED)?.first;
            edits.push(Saved { place: series.place, first, fields });
        }
    }
    Ok(edits)
}

fn restore(shelf: &Shelf, token: &str) -> R<usize> {
    let raw =
        shelf.own(LAST)?.filter(|raw| Print::of(raw.as_bytes()).to_string() == token).ok_or("That undo has expired")?;
    let edits: Vec<Saved> = serde_json::from_str(&raw)?;
    for e in &edits {
        let series = shelf.series_at(&e.place)?.filter(|s| s.first == e.first).ok_or(CHANGED)?;
        let now = shelf.told_of(series.id)?;
        for f in &e.fields {
            if now.get(&(f.what.clone(), f.spot)) != Some(&f.after) {
                return Err(CHANGED.into());
            }
            shelf.choose(&series, &f.what, f.spot, &f.before)?;
        }
    }
    shelf.unset(LAST)?;
    Ok(edits.len())
}

#[cfg(test)]
mod tests;
