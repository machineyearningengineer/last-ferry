//! What you remember about a comic, a film or anything else, whether or not it's here.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, more, most, unhex},
    find::{fit, fold},
    reading::called,
    shelf::{Entry, Id, Says, Series, Shelf, by_link, short, shown, spot},
};
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap, fmt::Write};

pub(crate) const REMEMBER: Action = Action {
    name: "remember",
    says: "Remember a comic, a book, a film or anything else, whether or not it's here, and how far you are. Saying it again changes it, and an empty text takes that part back",
    needs: &[
        may("title", Kind::Text, "What it's called"),
        may("id", Kind::Text, "The one to change, by its `id` from `remembered`. Its title or link will do too"),
        may("kind", Kind::Text, "What it is, in one word: comic, book, audio, film. comic unless you say otherwise"),
        may("link", Kind::Text, "Where else it's known, like anilist:30013, mal/manga:13 or isbn:9781421536255"),
        may("upto", Kind::Text, "The last chapter you finished, like 43 or 10.5"),
        may("began", Kind::Text, "When you began it: 2019, 2019-05 or 2019-05-03"),
        may("ended", Kind::Text, "When you finished it, written the same way"),
        may("series", Kind::Text, "It's this series here, by its `id` from the list of series"),
        may("not", Kind::Text, "It isn't this series here"),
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
        may("series", Kind::Text, "Only the one this series is, by its `id` from the list of series"),
        may("off", Kind::Yes, "The ones you removed instead"),
        may("after", Kind::Text, "Carry on from the `next` in the last answer"),
        may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
    ],
    does: Does::Looks,
    run: remembered,
};

/// A kind of thing: one plain word.
fn kind(text: &str) -> R<String> {
    let text = text.trim().to_lowercase();
    let fine = (1..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase());
    if fine { Ok(text) } else { Err("`kind` is one word in plain letters, like comic or film".into()) }
}
/// Where something is known, and what it goes by there. The second is empty to take it back.
fn link(text: &str) -> R<String> {
    let text = text.trim();
    let place = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'/' || b == b'-';
    let fine = text.split_once(':').is_some_and(|(at, id)| {
        (1..=40).contains(&at.len())
            && at.bytes().all(place)
            && id.len() <= 200
            && !id.starts_with("//")
            && !id.chars().any(|c| c.is_whitespace() || c.is_control())
    });
    if fine {
        Ok(text.into())
    } else {
        Err("`link` is a place and an id, like anilist:30013. It isn't an address".into())
    }
}
/// "043.50" is "43.5".
fn upto(text: &str) -> R<String> {
    let text = text.trim();
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |text: &str, most: usize| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    if text.is_empty() {
        return Ok(String::new());
    }
    if !digits(whole, 6) || !digits(part, 3) {
        return Err("`upto` is a chapter's number, like 43 or 10.5".into());
    }
    let (whole, part) = (whole.trim_start_matches('0'), part.trim_end_matches('0'));
    let whole = if whole.is_empty() { "0" } else { whole };
    Ok(if part.is_empty() { whole.into() } else { format!("{whole}.{part}") })
}
/// A year, a month or a day.
fn date(text: &str) -> R<String> {
    let text = text.trim();
    let parts: Vec<&str> = text.split('-').collect();
    let long = parts.iter().map(|part| part.len()).eq([4, 2, 2].into_iter().take(parts.len()));
    let n = |at: usize| parts.get(at).map_or(Some(1), |part| part.parse::<u32>().ok()).unwrap_or(0);
    let (year, month, day) = (n(0), n(1), n(2));
    let days = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    let fine = long && text.bytes().all(|b| b.is_ascii_digit() || b == b'-') && year > 0 && (1..=days).contains(&day);
    if text.is_empty() || fine { Ok(text.into()) } else { Err("A date is 2019, 2019-05 or 2019-05-03".into()) }
}
/// As much of a title as another device takes.
fn title(text: &str) -> String {
    let text = text.trim();
    let end = (0..=500).rev().find(|n| text.is_char_boundary(*n)).filter(|_| text.len() > 500);
    text[..end.unwrap_or(text.len())].trim_end().into()
}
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
    let Some(asked) = a.text("title").map(fold) else { return Ok(here.and_then(|n| all.get(n))) };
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
    for (what, read) in [("upto", upto as fn(&str) -> R<String>), ("began", date), ("ended", date)] {
        if let Some(text) = a.text(what) {
            says.push((what, 0, read(text)?));
        }
    }
    let [is, isnt] = ["series", "not"].map(|name| a.text(name).map(|_| called(a, &shelf, name)).transpose());
    let (is, isnt) = (is?, isnt?);
    for one in is.iter().chain(&isnt) {
        shelf.known(one)?;
    }

    // Nothing else can change what's remembered between looking for it and saying something about it.
    let change = shelf.begin()?;
    let (all, at) = (shelf.entries()?, shelf.tick()?);
    let which = if is.is_some() || isnt.is_some() { shelf.about_which(&all)? } else { BTreeMap::new() };
    let here = is.as_ref().or(isnt.as_ref()).and_then(|one| which.get(&one.id).copied());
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
            let name = told.clone().filter(|name| !name.is_empty()).or(is.as_ref().map(|one| title(&one.title)));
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
        let other = which.get(&series.id).and_then(|n| all.get(*n)).filter(|other| !other.every.contains(&id));
        if let Some(other) = other {
            shelf.part(series, &other.every, at)?;
        }
        shelf.join(series, &id, at)?;
    }
    if let Some(series) = &isnt {
        shelf.part(series, one.map_or(&[id], |one| &one.every), at)?;
    }
    let all = shelf.entries()?;
    let which = shelf.about_which(&all)?;
    let n = all.iter().position(|one| one.every.contains(&id)).ok_or("it was just here")?;
    let (mut data, text) = row(&shelf, &all, n, &which)?;
    change.finish()?;
    data["did"] = if new {
        "made"
    } else if off {
        "removed"
    } else if back {
        "back"
    } else {
        "changed"
    }
    .into();
    let did = if new {
        "Remembered"
    } else if off {
        "Removed"
    } else if back {
        "Back"
    } else {
        "Now"
    };
    Ok(Answer::new(data, format!("{did}: {text}")))
}

fn row(shelf: &Shelf, all: &[Entry], n: usize, which: &BTreeMap<i64, usize>) -> R<(Value, String)> {
    let one = all.get(n).ok_or("it isn't there")?;
    let [series, maybe] = shelf.series_for(one, n, which)?;
    let some = |what: &str| Some(one.told(what)).filter(|text| !text.is_empty());
    let mut text = format!("{} ({})", one.told("title"), one.told("entry"));
    for (what, says) in [("upto", "up to"), ("began", "began"), ("ended", "ended")] {
        if let Some(value) = some(what) {
            write!(text, ", {says} {value}")?;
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
        "upto": some("upto"), "began": some("began"), "ended": some("ended"), "removed": one.off,
        "series": list(&series), "maybe": list(&maybe)
    });
    Ok((data, text))
}
fn remembered(a: &Asked) -> R<Answer> {
    let (shelf, most, off) = (a.shelf()?, most(a), a.yes("off"));
    let (words, only) = (a.text("words").map(fold), a.text("kind").map(kind).transpose()?);
    let series = a.text("series").map(|_| called(a, &shelf, "series")).transpose()?;
    let all = shelf.entries()?;
    let which = shelf.about_which(&all)?;
    let mut fits: Vec<(Reverse<(i64, Id)>, usize)> = vec![];
    for (n, one) in all.iter().enumerate().filter(|(_, one)| one.off == off) {
        let called = words.as_ref().is_none_or(|words| fit(words, &fold(one.told("title"))).is_some());
        let here = series.as_ref().is_none_or(|series| which.get(&series.id) == Some(&n));
        if called && here && only.as_ref().is_none_or(|kind| one.told("entry") == kind) {
            fits.push((Reverse((one.at, one.id)), n));
        }
    }
    fits.sort();
    let (count, mut from) = (fits.len(), 0);
    if let Some((at, last)) = a.text("after").filter(|after| !after.is_empty()).map(after).transpose()? {
        from = fits.partition_point(|(spot, _)| *spot <= Reverse((at, last)));
    }
    let (mut rows, mut text) = (vec![], String::new());
    for (_, n) in fits.iter().skip(from).take(most) {
        let (data, says) = row(&shelf, &all, *n, &which)?;
        writeln!(text, "{says}\n  {}", hex(&all[*n].id))?;
        rows.push(data);
    }
    let last = from.saturating_add(rows.len());
    let next = last.checked_sub(1).filter(|_| last < count && !rows.is_empty()).and_then(|n| fits.get(n));
    let next = next.map(|(Reverse((at, id)), _)| format!("{at}-{}", hex(id)));
    if rows.is_empty() {
        text =
            if off { "You haven't removed any" } else { "Nothing yet. `ferry remember --title` adds something" }.into();
    }
    let data = json!({ "remembered": rows, "all": count, "next": next });
    text += &more(&data["next"], false);
    Ok(Answer::new(data, text.trim_end().into()))
}
fn after(text: &str) -> R<(i64, Id)> {
    let (at, last) = text.split_once('-').ok_or("`after` isn't from the last answer")?;
    Ok((at.parse().map_err(|_| "`after` isn't from the last answer")?, id(last)?))
}

#[cfg(test)]
mod tests;
