//! Piles of comics you put together yourself.
use crate::{
    R,
    about::Kind as About,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, many, one_series, sending, unhex},
    entry::title,
    find::fold,
    reading::called,
    shelf::{
        Shelf,
        piles::{Goes, Id, Pile},
    },
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

pub(crate) const PILES: Action = Action {
    name: "piles",
    says: "The piles you made, the last changed first. With an `id`, what's in that one, in order",
    needs: &[
        may("id", Kind::Text, "One pile, by its `id`"),
        may("series", Kind::Text, "Only the piles this series is in, by its `id` from the list of series"),
    ],
    does: Does::Looks,
    run: piles,
};
pub(crate) const PILE: Action = Action {
    name: "pile",
    says: "Make a pile of comics, or change one. It's only yours, a comic can be in many, and no file moves",
    needs: &[
        may("id", Kind::Text, "The pile to change, by its `id` from `piles`. Without one, it's a new pile"),
        may("name", Kind::Text, "What to call it. An empty name takes it off"),
        may("note", Kind::Text, "Why they're together, or anything else"),
        may("series", Kind::Text, "Begin it with this series, by its `id` from the list of series"),
        may("with", Kind::Text, "And this one after it. Two comics don't need a name"),
        may("cover", Kind::Text, "Show the cover of this series, which is in it. Empty for whichever is first"),
        may("off", Kind::Yes, "Remove the pile. Its comics stay where they are"),
        may("back", Kind::Yes, "Bring back a pile you removed"),
    ],
    does: Does::Changes,
    run: pile,
};
pub(crate) const PUT: Action = Action {
    name: "put",
    says: "Put a series in a pile, move it, or take it off one. With `pile` and `from`, it goes from one to the other",
    needs: &[
        may("series", Kind::Text, "The `id` from the list of series"),
        may("number", Kind::Number, "One in `from` that isn't on this shelf, by its `number` from `piles`"),
        may("pile", Kind::Text, "The pile it goes in, by its `id` from `piles`"),
        may("from", Kind::Text, "The pile it comes off"),
        may("before", Kind::Text, "Just before this series in the pile"),
        may("last", Kind::Yes, "At the end, if it's in the pile already"),
        may("back", Kind::Yes, "Where it was before it was taken off"),
    ],
    does: Does::Changes,
    run: put,
};

pub(crate) fn one(a: &Asked, shelf: &Shelf, name: &str) -> R<Pile> {
    let id = a.text(name).and_then(unhex).and_then(|id| Id::try_from(id).ok());
    let pile = shelf.pile(&id.ok_or_else(|| format!("`{name}` isn't from `piles`"))?)?;
    pile.ok_or_else(|| "There's no such pile".into())
}
/// What the shelf shows of a pile: its first few covers, the picked one on top.
fn short(shelf: &Shelf, pile: &Pile) -> R<Value> {
    let face = pile.all.iter().filter(|one| Some(one.number) == pile.face);
    let rest = pile.all.iter().filter(|one| Some(one.number) != pile.face);
    let mut covers = vec![];
    for part in face.chain(rest).filter_map(|one| one.part) {
        covers.extend(shelf.series_by(part)?.and_then(|series| series.cover).map(|cover| cover.to_string()));
        if covers.len() == 3 {
            break;
        }
    }
    let here = pile.all.iter().filter(|one| one.part.is_some()).count();
    Ok(json!({
        "id": hex(&pile.id), "name": pile.called, "title": pile.title(), "note": pile.note, "count": pile.all.len(),
        "here": here, "covers": covers, "first_title": pile.all.first().map(|member| &member.title)
    }))
}
fn told(shelf: &Shelf, pile: &Pile) -> R<Value> {
    let (sending, mut all, mut tags) = (sending(shelf)?, vec![], None::<Vec<String>>);
    for one in &pile.all {
        let series = one.part.map(|part| shelf.series_by(part)).transpose()?.flatten();
        if let Some(series) = &series {
            let its = shelf.called(series)?.into_iter().filter(|(kind, _)| *kind == About::Tag).map(|(_, tag)| tag);
            let its: BTreeMap<String, String> = its.map(|tag| (fold(&tag), tag)).collect();
            match &mut tags {
                Some(tags) => tags.retain(|tag| its.contains_key(&fold(tag))),
                None => tags = Some(its.into_values().collect()),
            }
        }
        let mut row = series.map_or_else(|| json!({ "id": null, "title": one.title }), |s| one_series(&s, &sending));
        row["number"] = one.number.into();
        row["face"] = (Some(one.number) == pile.face).into();
        all.push(row);
    }
    let mut data = short(shelf, pile)?;
    data["comics"] = all.into();
    // The ones on everything in it.
    data["tags"] = tags.unwrap_or_default().into();
    Ok(data)
}
fn line(pile: &Pile) -> String {
    format!("{} ({})", pile.title(), many(pile.all.len() as u64, "comic"))
}
fn piles(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    if a.text("id").is_some() {
        let pile = one(a, &shelf, "id")?;
        let mut text = line(&pile);
        if !pile.note.is_empty() {
            write!(text, "\n  {}", pile.note)?;
        }
        for one in &pile.all {
            write!(text, "\n  {}{}", one.title, if one.part.is_some() { "" } else { ", which isn't on this shelf" })?;
        }
        return Ok(Answer::new(json!({ "pile": told(&shelf, &pile)?, "removed": !pile.shows() }), text));
    }
    let only = a.text("series").map(|_| called(a, &shelf, "series")).transpose()?;
    let mut all = shelf.piles()?;
    all.retain(|pile| pile.shows() && only.as_ref().is_none_or(|series| pile.has(series)));
    let mut text: String = all.iter().map(|pile| format!("{}\n  {}\n", line(pile), hex(&pile.id))).collect();
    if all.is_empty() {
        text = if only.is_some() { "It isn't in a pile" } else { "No piles. `ferry pile` makes one" }.into();
    }
    let rows = all.iter().map(|pile| short(&shelf, pile)).collect::<R<Vec<_>>>()?;
    Ok(Answer::new(json!({ "piles": rows }), text.trim_end().into()))
}

fn pile(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let some = |name: &str| a.text(name).map(|_| called(a, &shelf, name)).transpose();
    let [series, with] = ["series", "with"].map(some);
    let (series, with) = (series?, with?);
    let change = shelf.begin()?;
    let old = a.text("id").map(|_| one(a, &shelf, "id")).transpose()?;
    let (off, back) = (a.yes("off"), a.yes("back"));
    let mut says = vec![];
    for (name, what) in [("name", "called"), ("note", "note")] {
        says.extend(a.text(name).map(|text| (what, title(text))));
    }
    if let Some(old) = &old {
        if series.is_some() || with.is_some() {
            return Err("`put` adds to a pile you have. `series` and `with` begin a new one".into());
        }
        if off && back {
            return Err("Say `off` or `back`, not both".into());
        }
        if old.off && !back {
            return Err("You removed that pile. `back` brings it back".into());
        }
        if off != old.off && (off || back) {
            says.push(("pile", if off { "" } else { "1" }.into()));
        }
    } else {
        let named = says.iter().any(|(_, text)| !text.is_empty());
        let two = matches!((&series, &with), (Some(one), Some(two)) if one.id != two.id);
        if off || back || a.text("cover").is_some() {
            return Err("Say which pile, with its `id` from `piles`".into());
        }
        if !named && !two {
            return Err("Give it a `name`, or two different comics: `series` and `with`".into());
        }
        says.push(("pile", "1".into()));
    }
    match (a.text("cover"), &old) {
        (Some(""), _) => says.push(("face", String::new())),
        (Some(_), Some(old)) => {
            let series = called(a, &shelf, "cover")?;
            let one = old.all.iter().find(|one| one.part == Some(series.id)).ok_or("That series isn't in this pile")?;
            says.push(("face", one.number.to_string()));
        }
        _ => {}
    }
    let id = shelf.heap(old.as_ref().map(|old| old.id), &says)?;
    for one in series.iter().chain(&with) {
        shelf.put_in(&id, one, &Goes::Along)?;
    }
    change.finish()?;
    let now = shelf.pile(&id)?.ok_or("it isn't there")?;
    let text = match (&old, off) {
        (None, _) => format!("Made {}\n  {}", line(&now), hex(&id)),
        (_, true) => format!("Removed {}. Its comics are still on your shelf", now.title()),
        _ => line(&now),
    };
    Ok(Answer::new(json!({ "pile": told(&shelf, &now)?, "removed": !now.shows() }), text))
}

fn put(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let some = |name: &str| a.text(name).map(|_| called(a, &shelf, name)).transpose();
    let [series, before] = ["series", "before"].map(some);
    let (series, before) = (series?, before?);
    let change = shelf.begin()?;
    let [to, from] = ["pile", "from"].map(|name| a.text(name).map(|_| one(a, &shelf, name)).transpose());
    let (to, from) = (to?, from?);
    if to.is_none() && from.is_none() {
        return Err("Say which `pile` it goes in, or which one it comes `from`".into());
    }
    if to.as_ref().is_some_and(|to| to.off) {
        return Err("You removed that pile. `ferry pile --back` brings it back".into());
    }
    let mut text = String::new();
    if let Some(from) = from.as_ref().filter(|from| to.as_ref().is_none_or(|to| to.id != from.id)) {
        let number = a.number("number").and_then(|n| i64::try_from(n).ok());
        let fits = |part: Option<i64>, n: i64| match &series {
            Some(series) => part == Some(series.id),
            None => Some(n) == number,
        };
        let one = from.all.iter().find(|one| fits(one.part, one.number)).ok_or("It isn't in that pile")?;
        shelf.take_off(&from.id, one.number)?;
        text = format!("{} is off {}", one.title, from.title());
    }
    if let Some(to) = &to {
        let series = series.as_ref().ok_or("Say which `series`, by its `id` from the list of series")?;
        let goes = match &before {
            Some(before) => Goes::Before(before),
            None if a.yes("back") => Goes::Back,
            None if a.yes("last") => Goes::Last,
            None => Goes::Along,
        };
        shelf.put_in(&to.id, series, &goes)?;
        text = format!("{} is in {}", series.title, to.title());
    }
    change.finish()?;
    let now = |pile: Option<Pile>| -> R<Value> {
        let now = pile.map(|pile| shelf.pile(&pile.id)).transpose()?.flatten();
        now.filter(Pile::shows).map_or(Ok(Value::Null), |pile| told(&shelf, &pile))
    };
    Ok(Answer::new(json!({ "pile": now(to)?, "from": now(from)? }), text))
}

#[cfg(test)]
mod tests;
