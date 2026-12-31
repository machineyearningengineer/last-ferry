//! What you remember about a comic, a film or anything else, whether or not it's here.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, more, most, unhex},
    chapter::written_number,
    find::{fit, fold},
    reading::called,
    shelf::{Entry, Id, Says, Series, Shelf, by_link, short, shown, spot},
};
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap, fmt::Write};

mod away;
mod whose;
mod words;
use away::{Aways, order};
pub(crate) use whose::{WHOSE, number};
pub(crate) use words::{address, date, kind, link, state, title, upto};

pub(crate) const REMEMBER: Action = Action {
    name: "remember",
    says: "Remember a comic, a book, a film or anything else, whether or not it's here, and how far you are. Saying it again changes it, and an empty text takes that part back",
    needs: &[
        may("title", Kind::Text, "What it's called"),
        may("id", Kind::Text, "The one to change, by its `id` from `remembered`. Its title or link will do too"),
        may("kind", Kind::Text, "What it is, in one word: comic, book, audio, film. comic unless you say otherwise"),
        may("link", Kind::Text, "Where else it's known, like anilist:30013, mal/manga:13 or isbn:9781421536255"),
        may("upto", Kind::Text, "The last chapter you finished, like 43 or 10.5"),
        may("state", Kind::Text, "How far along you are: want, reading, paused, dropped or finished"),
        may("began", Kind::Text, "When you began it: 2019, 2019-05 or 2019-05-03"),
        may("ended", Kind::Text, "When you finished it, written the same way"),
        may("series", Kind::Text, "It's this series here, by its `id` from the list of series"),
        may("not", Kind::Text, "It isn't this series here"),
        may(
            "other",
            Kind::Text,
            "With `series`: it's the same story as this other series here, so they share one place",
        ),
        may("off", Kind::Yes, "Remove it. Nothing in your folder changes"),
        may("back", Kind::Yes, "Bring back one you removed"),
        may("another", Kind::Yes, "Make a new one, though you remember something with that title already"),
    ],
    does: Does::Changes,
    run: remember,
};
pub(crate) const REMEMBERED: Action = Action {
    name: "remembered",
    says: "What you remember, the last changed first, and which series here each one is. `maybe` only has the same name",
    needs: &[
        may("words", Kind::Text, "Only the ones called something like this"),
        may("kind", Kind::Text, "Only this kind, such as film"),
        may("state", Kind::Text, "Only the ones you want, are reading, paused, dropped or finished"),
        may("series", Kind::Text, "Only the one this series is, by its `id` from the list of series"),
        may("maybe", Kind::Yes, "Only the ones that could be a series here, so you can say if they are"),
        may(
            "away",
            Kind::Yes,
            "Only the comics and books that nothing here is, or could be. What you're reading comes first",
        ),
        may("only", Kind::Text, "With `away`: new, reading or read, or nocopy for the ones on no server either"),
        may(
            "online",
            Kind::Text,
            "With `away`: leave out what you're reading on a server. An `at`, a tab and its name on each line",
        ),
        may("off", Kind::Yes, "The ones you removed instead"),
        may("after", Kind::Text, "Carry on from the `next` in the last answer"),
        crate::actions::MOST,
    ],
    does: Does::Looks,
    run: remembered,
};

fn id(text: &str) -> R<Id> {
    let id = unhex(text).and_then(|id| Id::try_from(id).ok());
    id.ok_or_else(|| "`id` isn't from `remembered`".into())
}
/// What an `id` is called, for a list somebody says yes to.
pub(crate) fn known(shelf: &Shelf, text: &str) -> R<Option<String>> {
    let Ok(id) = id(text) else { return Ok(None) };
    let one = shelf.entries()?.into_iter().find(|one| one.every.contains(&id));
    Ok(one.map(|one| format!("{} ({}) [{}]", shown(one.told("title")), one.told("entry"), short(text))))
}

/// Known somewhere under another id than this link says, so it's something else.
fn apart(one: &Entry, link: &str) -> bool {
    let at = |link: &str| link.split(':').next().map(String::from);
    one.links.iter().any(|other| other != link && at(other) == at(link))
}
/// The one that was meant, if you remember it.
fn meant<'a>(a: &Asked, all: &'a [Entry], kind: &str, link: Option<&str>, here: Option<usize>) -> R<Option<&'a Entry>> {
    let back = a.yes("back");
    if let Some(given) = a.text("id") {
        let given = id(given)?;
        let one =
            all.iter().find(|one| one.every.contains(&given)).ok_or("You don't remember anything with that `id`")?;
        return match (one.off, back) {
            (true, false) => Err(format!("You removed {}. `back` brings it back", one.told("title")).into()),
            _ => Ok(Some(one)),
        };
    }
    let mut pool = all.iter().filter(|one| one.off == back);
    if let Some(one) = link.and_then(|link| pool.clone().find(|one| one.links.contains(link))) {
        return Ok(Some(one));
    }
    let Some(asked) = a.text("title").map(|name| fold(&title(name))) else { return Ok(here.and_then(|n| all.get(n))) };
    if a.yes("another") {
        return Ok(None);
    }
    let fits = |one: &&Entry| {
        one.told("entry") == kind && fold(one.told("title")) == asked && !link.is_some_and(|link| apart(one, link))
    };
    let first = pool.find(fits);
    let more: Vec<_> = pool.filter(fits).collect();
    if let (Some(first), false) = (first, more.is_empty()) {
        let ids: Vec<_> = more.into_iter().chain([first]).map(|one| hex(&one.id)).collect();
        return Err(format!("You remember {} of those. Say which with its `id`: {}", ids.len(), ids.join(", ")).into());
    }
    Ok(first)
}

fn remember(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (off, back) = (a.yes("off"), a.yes("back"));
    if off && back {
        return Err("Say `off` or `back`, not both".into());
    }
    let link = a.text("link").map(link).transpose()?;
    let whole = link.as_deref().filter(|link| !link.ends_with(':'));
    let said = a.text("kind").map(kind).transpose()?;
    let kind = said.clone().unwrap_or_else(|| "comic".into());
    let mut says: Vec<Says> = vec![];
    for (what, read) in [("upto", upto as fn(&str) -> R<String>), ("state", state), ("began", date), ("ended", date)] {
        if let Some(text) = a.text(what) {
            says.push((what, 0, read(text)?));
        }
    }
    // A day you finished it says that you did.
    if a.text("state").is_none() && says.iter().any(|(what, _, day)| *what == "ended" && !day.is_empty()) {
        says.push(("state", 0, "finished".into()));
    }
    let [is, isnt, other] =
        ["series", "not", "other"].map(|name| a.text(name).map(|_| called(a, &shelf, name)).transpose());
    let (is, isnt, other) = (is?, isnt?, other?);
    if let Some(other) = &other {
        let clear = ["id", "title", "link", "not"].iter().all(|name| a.text(name).is_none());
        if !clear || is.as_ref().is_none_or(|is| is.id == other.id) {
            return Err("`other` goes with a different `series`, and nothing else that says which".into());
        }
    }
    for one in is.iter().chain(&isnt).chain(&other) {
        shelf.known(one)?;
    }

    // Nothing else can change what's remembered between looking for it and saying something about it.
    let change = shelf.begin()?;
    let (all, at) = (shelf.entries()?, shelf.tick()?);
    let which =
        if is.is_some() || isnt.is_some() || other.is_some() { shelf.about_which(&all)? } else { BTreeMap::new() };
    let here = other.as_ref().or(is.as_ref()).or(isnt.as_ref()).and_then(|one| which.get(&one.id).copied());
    let one = meant(a, &all, &kind, whole, here)?;
    let new = one.is_none();
    if new && (off || back || (isnt.is_some() && is.is_none())) {
        return Err("You don't remember anything like that. `remembered` lists what you do".into());
    }
    let told = a.text("title").map(title);
    // Its own title only changes if that isn't how it was found.
    let renames = a.text("id").is_some() || whole.is_some_and(|link| one.is_some_and(|one| one.links.contains(link)));
    let id = match one {
        Some(one) => a.text("id").map_or(Ok(one.id), id)?,
        None => {
            let name = told
                .clone()
                .filter(|name| !name.is_empty())
                .or(other.as_ref().or(is.as_ref()).map(|one| title(&one.title)));
            says.push(("title", 0, name.ok_or("What's it called? Say its `title`")?));
            says.push(("off", 0, String::new()));
            let known = |id: &Id| all.iter().any(|one| !one.off && one.every.contains(id));
            match whole.map(by_link).filter(|id| !known(id)) {
                Some(id) => id,
                None => {
                    let mut id = Id::default();
                    getrandom::fill(&mut id).map_err(|_| "couldn't make a number for it")?;
                    id
                }
            }
        }
    };
    if new || (said.is_some() && a.text("title").is_none_or(|_| renames)) {
        says.push(("entry", 0, kind));
    }
    if let Some(name) = told.filter(|name| !new && renames && !name.is_empty()) {
        says.push(("title", 0, name));
    }
    if let Some(link) = &link {
        says.push(("link", spot(link), whole.unwrap_or_default().into()));
    }
    // Saying the same again doesn't move it to the top.
    says.retain(|(what, spot, value)| new || *spot != 0 || one.is_some_and(|one| one.told(what) != value));
    says.retain(|(what, _, value)| what != &"link" || !one.is_some_and(|one| one.links.contains(value)));
    shelf.note(&id, says, at)?;
    for each in one.iter().flat_map(|one| &one.every).filter(|_| off || back) {
        shelf.note(each, [("off", 0, if off { "1" } else { "" }.into())], at)?;
    }
    if let Some(series) = &is {
        let was = which.get(&series.id).and_then(|n| all.get(*n)).filter(|was| !was.every.contains(&id));
        if let Some(was) = was {
            shelf.part(series, &was.every, at)?;
            // Two places in one story come to the furthest. If it was the wrong story, that place says nothing.
            let far = |one: Option<&Entry>| one.and_then(|one| written_number(one.told("upto")));
            if other.is_none() {
                shelf.carry_place(series.id, true)?;
            } else if far(Some(was)) > far(one) {
                shelf.note(&id, [("upto", 0, was.told("upto").into())], at)?;
            }
        }
        if let Some(other) = &other {
            shelf.join(other, &id, at)?;
        }
        shelf.join(series, &id, at)?;
    }
    if let Some(series) = &isnt {
        shelf.part(series, one.map_or(&[id], |one| &one.every), at)?;
        shelf.carry_place(series.id, true)?;
    }
    shelf.carry_on([id])?;
    shelf.meet_all()?;
    let all = shelf.entries()?;
    let which = shelf.about_which(&all)?;
    let n = all.iter().position(|one| one.every.contains(&id)).ok_or("it was just here")?;
    let (mut data, text) = row(&shelf, &all, n, &which)?;
    change.finish()?;
    let (label, did) = if new {
        ("made", "Remembered")
    } else if off {
        ("removed", "Removed")
    } else if back {
        ("back", "Back")
    } else {
        ("changed", "Now")
    };
    data["did"] = label.into();
    Ok(Answer::new(data, format!("{did}: {text}")))
}

fn row(shelf: &Shelf, all: &[Entry], n: usize, which: &BTreeMap<i64, usize>) -> R<(Value, String)> {
    let one = all.get(n).ok_or("it isn't there")?;
    let [series, maybe] = shelf.series_for(one, n, which)?;
    let some = |what: &str| Some(one.told(what)).filter(|text| !text.is_empty());
    let mut text = format!("{} ({})", one.told("title"), one.told("entry"));
    for (what, says) in
        [("state", ""), ("upto", "up to "), ("began", "began "), ("ended", "ended "), ("score", "score ")]
    {
        if let Some(value) = some(what) {
            write!(text, ", {says}{value}")?;
        }
    }
    let names = |all: &[Series]| all.iter().map(|one| one.title.clone()).collect::<Vec<_>>().join(", ");
    if !series.is_empty() {
        write!(text, ". Here: {}", names(&series))?;
    } else if !maybe.is_empty() {
        write!(text, ". Maybe here: {}", names(&maybe))?;
    }
    let list =
        |all: &[Series]| all.iter().map(|s| json!({ "id": hex(&s.place), "title": s.title })).collect::<Vec<_>>();
    let ids: Vec<_> = one.every.iter().map(|id| hex(id)).collect();
    let data = json!({
        "id": hex(&one.id), "ids": ids, "title": one.told("title"), "kind": one.told("entry"), "links": one.links,
        "score": some("score"), "upto": some("upto"), "state": some("state"), "began": some("began"), "ended": some("ended"), "removed": one.off,
        "series": list(&series), "maybe": list(&maybe)
    });
    Ok((data, text))
}
fn remembered(a: &Asked) -> R<Answer> {
    let (shelf, most, off) = (a.shelf()?, most(a), a.yes("off"));
    let (words, only) = (a.text("words").map(fold), a.text("kind").map(kind).transpose()?);
    let along = a.text("state").map(state).transpose()?;
    let series = a.text("series").map(|_| called(a, &shelf, "series")).transpose()?;
    let all = shelf.entries()?;
    let which = shelf.about_which(&all)?;
    let away = a.yes("away").then(|| Aways::read(a, &shelf, &all, &which)).transpose()?;
    let part = a.text("only");
    if part.is_some_and(|part| away.is_none() || !["new", "reading", "read", "nocopy"].contains(&part)) {
        return Err("`only` is new, reading, read or nocopy, and goes with `away`".into());
    }
    // What came at once goes by its name, or a long list from elsewhere would be in no order at all.
    let mut fits: Vec<(Reverse<i64>, String, usize)> = vec![];
    for (n, one) in all.iter().enumerate().filter(|(_, one)| one.off == off) {
        let called = words.as_ref().is_none_or(|words| fit(words, &fold(one.told("title"))).is_some());
        let here = series.as_ref().is_none_or(|series| which.get(&series.id) == Some(&n));
        let along = along.as_ref().is_none_or(|along| one.told("state") == along);
        let fit = called && here && along && only.as_ref().is_none_or(|kind| one.told("entry") == kind);
        if fit
            && away.as_ref().is_none_or(|away| away.has(n, part))
            && (!a.yes("maybe")
                || matches!(&shelf.series_for(one, n, &which)?, [is, maybe] if is.is_empty() && !maybe.is_empty()))
        {
            fits.push((order(one, away.is_some()), fold(one.told("title")), n));
        }
    }
    fits.sort();
    let (count, mut from) = (fits.len(), 0);
    if let Some((at, last)) = a.text("after").filter(|after| !after.is_empty()).map(after).transpose()? {
        // One that changed since is somewhere else now, so what came with it is said again. None is missed.
        let still = fits.iter().position(|(was, _, n)| was.0 == at && all.get(*n).is_some_and(|one| one.id == last));
        from = still.map_or_else(|| fits.partition_point(|(was, ..)| was.0 > at), |n| n + 1);
    }
    let (mut rows, mut text) = (vec![], String::new());
    for (.., n) in fits.iter().skip(from).take(most) {
        let (mut data, says) = row(&shelf, &all, *n, &which)?;
        if let Some(away) = &away {
            data["at"] = json!(away.at(*n));
        }
        writeln!(text, "{says}\n  {}", hex(&all[*n].id))?;
        rows.push(data);
    }
    let last = from.saturating_add(rows.len());
    let next = last.checked_sub(1).filter(|_| last < count && !rows.is_empty()).and_then(|n| fits.get(n));
    let next = next.and_then(|(at, _, n)| Some(format!("{}-{}", at.0, hex(&all.get(*n)?.id))));
    if rows.is_empty() {
        text = match (off, all.iter().any(|one| one.off == off)) {
            (true, false) => "You haven't removed any",
            (true, true) => "No removed titles match",
            (false, true) => "None of what you remember",
            (false, false) => "Nothing yet. `ferry remember --title` adds something",
        }
        .into();
    }
    let counts = away.map(|away| away.counts());
    let data = json!({ "remembered": rows, "all": count, "next": next, "counts": counts });
    if last > from {
        text += &more(&data["next"], false);
    }
    Ok(Answer::new(data, text.trim_end().into()))
}
fn after(text: &str) -> R<(i64, Id)> {
    let (at, last) = text.split_once('-').ok_or("`after` isn't from the last answer")?;
    Ok((at.parse().map_err(|_| "`after` isn't from the last answer")?, id(last)?))
}

#[cfg(test)]
pub(crate) mod tests;
