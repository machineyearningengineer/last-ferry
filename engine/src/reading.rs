//! What a reader needs: the pages, where you are, what's next, and the pages you marked.
use crate::{
    R,
    about::Kind,
    actions::{Answer, Asked},
    answers::{self, hex, many, more, most, one_series, sending, unhex},
    chapter, coming,
    liking::rated,
    shelf::{At, Chapter, Elsewhere, Found, Reached, Series, Shelf, Way, Work},
    spread,
};
use ferry_core::{Print, picture::Size};
use serde_json::{Value, json};
use std::fmt::Write;
pub(crate) fn work(a: &Asked, shelf: &Shelf) -> R<Work> {
    let release = a.text("release").and_then(Print::read).ok_or("`release` isn't from the list of works")?;
    shelf.work_of(&release)?.ok_or_else(|| "There's no such work on this shelf".into())
}
pub(crate) fn series(a: &Asked, shelf: &Shelf) -> R<Series> {
    called(a, shelf, "series")
}
/// The series that this part of what was asked is about.
pub(crate) fn called(a: &Asked, shelf: &Shelf, name: &str) -> R<Series> {
    let wrong = || format!("`{name}` isn't from the list of series");
    let place = a.text(name).and_then(unhex).ok_or_else(wrong)?;
    shelf.series_at(&place)?.ok_or_else(|| "There's no such series on this shelf".into())
}

/// Your choice comes first. Pages at least twice as tall as they're wide are a strip, because one of those shrunk to fit a
/// screen can't be read. Then it's what this chapter says, and if it says nothing, what the rest of its series does.
fn way(chosen: Option<Way>, leftward: bool, pages: &[Size], series: Option<Way>) -> Way {
    let tall = pages.iter().filter(|p| p.tall >= p.wide.saturating_mul(2)).count();
    match chosen {
        Some(way) => way,
        None if tall * 2 > pages.len() => Way::Down,
        None if leftward => Way::Rtl,
        None => series.unwrap_or(Way::Ltr),
    }
}
/// Enough to open one edition, and to tell it from the others.
fn link(work: &Work) -> Value {
    let number = |n: Option<u32>| n.map(chapter::shown);
    let (place, fragment) = work.destination(work.at.page);
    json!({
        "title": work.title, "label": work.label, "name": work.name, "date": work.date, "maker": work.maker,
        "lang": work.lang, "revision": u64::from(work.revision).max(work.fix.number), "volume": number(work.volume), "number": number(work.number),
        "release": work.release.map(|p| p.to_string()), "page": work.at.page, "pages": work.pages,
        "place": place, "fragment": fragment, "done": work.at.done,
        "away": work.away(), "opens": work.cover.is_some(), "newer": work.fix.newer.map(|p| p.to_string()), "note": work.fix.note, "changed": work.fix.changed,
        "fixed": (!work.fix.pages.is_empty()).then_some(&work.fix.pages)
    })
}
pub(crate) fn one_work(w: &Work, sending: &[i64]) -> Value {
    let mut row = link(w);
    row["series"] = w.series.as_deref().into();
    row["bytes"] = w.bytes.into();
    row["cover"] = w.cover.map(|p| p.to_string()).into();
    row["sending"] = sending.contains(&w.id).into();
    row
}
/// Each chapter once, as the edition to open, with the `others` beside it.
pub(crate) fn chapters(all: &[Chapter], next: Option<String>, sending: &[i64]) -> R<Answer> {
    let row = |c: &Chapter| {
        let mut row = one_work(&c.work, sending);
        row["done"] = c.done.into();
        row["missing"] = c.missing.into();
        row["others"] = c.others.iter().map(link).collect();
        row
    };
    let mut text = String::new();
    for c in all {
        if c.missing > 0 {
            writeln!(text, "  {} missing here", many(c.missing.into(), "chapter"))?;
        }
        let name = if c.work.name.is_empty() { String::new() } else { format!(": {}", c.work.name) };
        let by = if c.work.maker.is_empty() { String::new() } else { format!(", by {}", c.work.maker) };
        let more = if c.others.is_empty() {
            String::new()
        } else {
            format!(", {} more", many(c.others.len() as u64, "edition"))
        };
        let was = c.work.fix.changed.as_ref().map(|was| format!(". {was}")).unwrap_or_default();
        writeln!(text, "{}{name} ({}{by}{more}){was}", c.work.label, many(c.work.pages, "page"))?;
    }
    let data = json!({ "works": all.iter().map(row).collect::<Vec<_>>(), "next": next });
    text += &more(&data["next"], all.is_empty());
    Ok(Answer::new(data, text))
}

pub(crate) fn pages(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let data = crate::portable::pages(a, &shelf)?;
    let mut text =
        format!("{}, {}", data["title"], many(data["pages"].as_array().map_or(0, |p| p.len() as u64), "page"));
    if let Some(page) = data["page"].as_u64() {
        text += &format!(". You're on page {page}");
    }
    for e in data["elsewhere"].as_array().into_iter().flatten() {
        let who = if e["here"] == true { "This device" } else { e["name"].as_str().unwrap_or("") };
        text += &format!(". {who} was on page {}", e["page"]);
    }
    crate::portable::describe(&data, &mut text)?;
    Ok(Answer::new(data, text))
}
/// Everything needed to lay out a whole work before any page arrives. `rows` says how many pages sit side by side on a
/// wide screen.
pub(crate) fn chapter(shelf: &Shelf, work: &Work) -> R<Value> {
    let found = shelf.pages_of(work.id)?;
    let sizes: Vec<Size> = found.iter().map(|f| f.size).collect();
    let series = shelf.series_of(work.id)?;
    let chosen = series.as_ref().map(|s| shelf.way(s)).transpose()?.flatten();
    let leans = series.as_ref().map(|s| shelf.leans(s)).transpose()?.flatten();
    let (before, after) = shelf.beside(work)?;
    let (mine, others): (Vec<Work>, Vec<Work>) = shelf.editions(work)?.into_iter().partition(|w| w.id == work.id);
    let work = mine.first().unwrap_or(work);
    let after = after.map(|(next, missing)| {
        let mut row = link(&next);
        row["missing"] = missing.into();
        row
    });
    // Which pages are still to come. The reader shows a gap there, and looks again now and then.
    let missing: Vec<usize> = if !work.here() {
        let have = coming::have(shelf, found.iter().map(|f| f.print))?;
        let gaps = found.iter().enumerate().filter(|(n, f)| f.opens() && !have.has(*n));
        gaps.map(|(n, _)| n + 1).collect()
    } else {
        vec![]
    };
    let note = work.release.filter(|_| !work.here()).and_then(|p| coming::Note::open(&shelf.root, p));
    let with = note.as_ref().map(|note| shelf.device_at(&note.from)).transpose()?.flatten();
    let elsewhere = |e: &Elsewhere| json!({ "name": e.name, "page": e.page, "here": e.here });
    let mut out = link(work);
    let more = json!({
        "series": series.as_ref().and_then(|s| s.nickname.as_deref()).or(work.series.as_deref()), "series_id": series.map(|s| hex(&s.place)), "others": others.iter().map(link).collect::<Vec<_>>(),
        "way_chosen": chosen.is_some(), "missing": missing, "asks": work.away() == "asleep" && !found.iter().all(Found::opens),
        "stuck": note.and_then(|note| note.why(&shelf.root)), "with": with,
        "elsewhere": shelf.elsewhere(work)?.iter().map(elsewhere).collect::<Vec<_>>(),
        "marks": shelf.marks_in(work)?, "before": before.as_ref().map(link), "after": after
    });
    if let (Some(out), Value::Object(more)) = (out.as_object_mut(), more) {
        out.extend(more);
    }
    laid_out(&mut out, &found, &sizes);
    out["way"] = way(chosen, work.leftward, &sizes, leans).name().into();
    Ok(out)
}
/// The pages in reading order, and which of them share a row.
fn laid_out(out: &mut Value, found: &[Found], sizes: &[Size]) {
    let row = |f: &Found| json!({ "print": f.print.to_string(), "wide": f.size.wide, "tall": f.size.tall, "opens": f.opens() });
    out["pages"] = found.iter().map(row).collect();
    out["rows"] = json!(spread::rows(sizes));
}

/// Where you are in everything you've opened, for our own page in a browser.
pub(crate) fn places(shelf: &Shelf) -> R<Value> {
    let row = |(release, page, of, done, seen): &Reached| (release.to_string(), json!([page, of, done, seen]));
    Ok(Value::Object(shelf.opened()?.iter().map(row).collect()))
}
/// Takes in where you are from that page: `{"release": "…", "page": 3}` or a compact place.
pub(crate) fn placed(shelf: &Shelf, given: &[u8]) -> R<()> {
    let at: Value = serde_json::from_slice(given)?;
    let release = at["release"].as_str().and_then(Print::read).ok_or("which chapter?")?;
    let work = shelf.work_of(&release)?.ok_or("There's no such work on this shelf")?;
    let page = at.get("page").map(|p| p.as_u64().ok_or("which page?")).transpose()?;
    let place = at.get("place").map(|p| p.as_str().ok_or("which place?")).transpose()?;
    let page = shelf
        .position(&work, page, place)?
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or("which page?")?;
    reached(shelf, &work, page, false).map(drop)
}
fn reached(shelf: &Shelf, work: &Work, page: u32, skipped: bool) -> R<At> {
    let at = shelf.read_to(work, page, skipped)?;
    // A trial writes nothing in the folder.
    if !shelf.is_trial()?
        && let (Some(page), Some(note)) = (at.page, work.release.and_then(|p| coming::Note::open(&shelf.root, p)))
    {
        note.read_to(&shelf.root, page.saturating_sub(1) as usize)?; // so those pages come first
    }
    Ok(at)
}
pub(crate) fn read(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let work = work(a, &shelf)?;
    if a.yes("upto") {
        if a.number("page").is_some() || a.text("place").is_some() || a.yes("skipped") || a.yes("off") {
            return Err("`upto` goes by itself".into());
        }
        let title = work.title.clone();
        let was = shelf.read_up_to(work)?;
        let row = |w: &Work| json!({ "release": w.release.map(|p| p.to_string()), "page": w.at.page });
        let text = match was.len() {
            0 => format!("You'd already read everything up to {title}"),
            n => format!("Marked {} as read, up to {title}", many(n as u64, "chapter")),
        };
        return Ok(Answer::new(json!({ "was": was.iter().map(row).collect::<Vec<_>>() }), text));
    }
    let page = shelf
        .position(&work, a.number("page"), a.text("place"))?
        .map_or(u32::MAX, |n| u32::try_from(n).unwrap_or(u32::MAX));
    let at = if a.yes("off") { shelf.unread(&work)? } else { reached(&shelf, &work, page, a.yes("skipped"))? };
    let text = match (at.page, at.done) {
        (None, _) => format!("{} is unread again", work.title),
        (Some(_), true) => format!("You've read {}", work.title),
        (Some(page), false) => format!("You're on page {page} of {} in {}", work.pages, work.title),
    };
    let (place, fragment) = work.destination(at.page);
    Ok(Answer::new(
        json!({ "page": at.page, "place": place, "fragment": fragment, "pages": work.pages, "done": at.done }),
        text,
    ))
}

pub(crate) fn mark(a: &Asked) -> R<Answer> {
    let (shelf, off) = (a.shelf()?, a.yes("off"));
    let work = work(a, &shelf)?;
    let page = match shelf.position(&work, a.number("page"), a.text("place"))? {
        Some(n) => {
            u32::try_from(n).ok().filter(|n| *n > 0 && u64::from(*n) <= work.pages).ok_or("There's no such page")?
        }
        None => work.at.page.ok_or("Which page? You haven't started this one")?,
    };
    shelf.mark(&work, page, off)?;
    let text = format!("{} page {page} of {}", if off { "Took the mark off" } else { "Marked" }, work.title);
    let (place, fragment) = work.destination(Some(page));
    Ok(Answer::new(json!({ "marks": shelf.marks_in(&work)?, "place": place, "fragment": fragment }), text))
}
pub(crate) fn marks(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let legacy = a.number("before").unwrap_or(i64::MAX as u64).to_string();
    let all = shelf.marks(a.text("before").unwrap_or(&legacy), most)?;
    let row = |m: &crate::shelf::Mark| {
        let release = m.work.release.map(|p| p.to_string());
        let (place, fragment) = m.work.destination(Some(m.page));
        json!({ "title": m.work.title, "label": m.work.label, "series": m.work.series, "release": release, "page": m.page, "place": place, "fragment": fragment, "print": m.print.to_string() })
    };
    let line = |m: &crate::shelf::Mark| {
        let series = m.work.series.as_deref().map(|s| format!("{s}, ")).unwrap_or_default();
        let name = if series.is_empty() { &m.work.title } else { &m.work.label };
        format!("{series}{name}, page {}\n", m.page)
    };
    let text = if all.is_empty() { "Nothing marked".into() } else { all.iter().map(line).collect::<String>() };
    let next = all.last().filter(|_| all.len() == most).map(|m| &m.cursor);
    let data = json!({ "marks": all.iter().map(row).collect::<Vec<_>>(), "next": next });
    Ok(Answer::new(data, text.trim_end().into()))
}

pub(crate) fn reading(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (all, sending) = (shelf.reading(most(a))?, sending(&shelf)?);
    let row = |(s, w): &(Series, Work)| -> R<Value> {
        let mut row = one_series(s, &sending);
        row["now"] = link(w);
        row["preview"] = shelf.preview(w)?.map(|p| p.to_string()).into();
        Ok(row)
    };
    let line = |(s, w): &(Series, Work)| {
        let page = w.at.page.map(|p| format!(", page {p} of {}", w.pages)).unwrap_or_default();
        format!("{}: {}{page}\n", s.display(), w.title)
    };
    let text = if all.is_empty() { "Nothing started".into() } else { all.iter().map(line).collect::<String>() };
    Ok(Answer::new(json!({ "series": all.iter().map(row).collect::<R<Vec<_>>>()? }), text.trim_end().into()))
}

/// How long ago, for a person.
fn since(ago: Option<u64>) -> String {
    let some = |n: u64, what| format!("{} ago", many(n, what));
    match ago {
        None => "some time ago".into(),
        Some(s) if s < 120 => "just now".into(),
        Some(s) if s < 2 * 3600 => some(s / 60, "minute"),
        Some(s) if s < 48 * 3600 => some(s / 3600, "hour"),
        Some(s) => some(s / 86400, "day"),
    }
}
/// One series, for the page you see before you start reading.
pub(crate) fn about(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let names = shelf.called(&series)?;
    let of = |kind| names.iter().filter(|(k, _)| *k == kind).map(|(_, n)| n.as_str()).collect::<Vec<_>>();
    let now = shelf.now_in(&series)?;
    let mut data = one_series(&series, &sending(&shelf)?);
    data["original_title"] = series.title.as_str().into();
    data["blurb"] = series.blurb.as_str().into();
    data["also"] = of(Kind::Also).into();
    data["people"] = of(Kind::Person).into();
    data["tags"] = of(Kind::Tag).into();
    crate::correct::sources(&shelf, &mut data)?;
    data["makers"] = shelf.makers(&series)?.into();
    data["maker"] = shelf.maker(&series)?.into();
    data["way"] = shelf.way(&series)?.map(Way::name).into();
    data["private"] = shelf.is_private(&series)?.into();
    data["now"] = now.as_ref().map(link).into();
    let mut text = format!("{}, {}, {} read", series.display(), answers::chapter_count(&series), series.done);
    write!(text, "\n{} of {} saved on this device", series.saved, series.chapters)?;
    if let Some(rating) = series.rating {
        write!(text, "\nRated: {}", rated(rating))?;
    }
    let mut with = vec![];
    for k in shelf.keepers(&series)? {
        let ago = k.heard.map(|at| answers::now().saturating_sub(at));
        let whose = if k.yours { "" } else { ", which isn't one of your devices" };
        write!(text, "\n{} only on {}{whose}, last heard from {}", k.works, k.name, since(ago))?;
        with.push(json!({ "name": k.name, "yours": k.yours, "works": k.works, "ago": ago, "when": since(ago) }));
    }
    data["with"] = with.into();
    for (name, list) in [("Also called", of(Kind::Also)), ("By", of(Kind::Person)), ("Tags:", of(Kind::Tag))] {
        if !list.is_empty() {
            text += &format!("\n{name} {}", list.join(", "));
        }
    }
    if !series.blurb.is_empty() {
        text += &format!("\n\n{}", series.blurb);
    }
    Ok(Answer::new(data, text))
}
pub(crate) fn stay(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let maker = a.text("maker").filter(|m| !m.is_empty());
    if let Some(maker) = maker
        && !shelf.makers(&series)?.iter().any(|m| m == maker)
    {
        return Err(format!("Nothing in {} says it's by {maker}", series.display()).into());
    }
    shelf.stay(&series, maker)?;
    let text = match maker {
        Some(maker) => format!("{} opens {maker}'s edition when there is one", series.display()),
        None => format!("{} opens the edition most like the last one you read", series.display()),
    };
    Ok(Answer::new(json!({ "maker": maker }), text))
}
pub(crate) fn turn(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let way = match a.text("way").unwrap_or("") {
        "auto" => None,
        name => Some(Way::read(name).ok_or("It's ltr, rtl, down or auto")?),
    };
    shelf.turn(&series, way)?;
    let text = match way {
        Some(Way::Ltr) => "reads from left to right",
        Some(Way::Rtl) => "reads from right to left",
        Some(Way::Down) => "reads as one long strip",
        None => "reads whichever way it says",
    };
    Ok(Answer::new(json!({ "way": way.map(Way::name) }), format!("{} {text}", series.display())))
}
