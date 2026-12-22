//! What a reader needs: the pages, where you are, what's next, and the pages you marked.
use crate::{
    R,
    about::Kind,
    actions::{Answer, Asked},
    answers::{hex, many, most, one_series, sending, unhex},
    shelf::{Found, Series, Shelf, Way, Work},
};
use ferry_core::{Print, spread};
use serde_json::{Value, json};

fn work(a: &Asked, shelf: &Shelf) -> R<Work> {
    let release = a.text("release").and_then(Print::read).ok_or("`release` isn't from the list of works")?;
    shelf.work_of(&release)?.ok_or_else(|| "There's no such work on this shelf".into())
}
fn series(a: &Asked, shelf: &Shelf) -> R<Series> {
    let place = a.text("series").and_then(unhex).ok_or("`series` isn't from the list of series")?;
    shelf.series_at(&place)?.ok_or_else(|| "There's no such series on this shelf".into())
}

/// Your choice comes first, then what the comic says. If it says nothing, pages at least twice as tall as they're wide
/// are a strip, because one of those shrunk to fit a screen can't be read.
fn way(chosen: Option<Way>, leftward: bool, pages: &[Found]) -> Way {
    let tall = pages.iter().filter(|p| p.size.tall >= p.size.wide.saturating_mul(2)).count();
    match chosen {
        Some(way) => way,
        None if tall * 2 > pages.len() => Way::Down,
        None if leftward => Way::Rtl,
        None => Way::Ltr,
    }
}
fn link(work: &Work) -> Value {
    let release = work.release.map(|p| p.to_string());
    json!({ "title": work.title, "name": work.name, "release": release, "page": work.at.page, "pages": work.pages, "done": work.at.done })
}

pub(crate) fn pages(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let data = chapter(&shelf, &work(a, &shelf)?)?;
    let mut text =
        format!("{}, {}", data["title"], many(data["pages"].as_array().map_or(0, |p| p.len() as u64), "page"));
    if let Some(page) = data["page"].as_u64() {
        text += &format!(". You're on page {page}");
    }
    Ok(Answer::new(data, text))
}
/// Everything needed to lay out a whole work before any page arrives. `rows` says how many pages sit side by side on a
/// wide screen.
pub(crate) fn chapter(shelf: &Shelf, work: &Work) -> R<Value> {
    let found = shelf.pages_of(work.id)?;
    let row = |f: &Found| json!({ "print": f.print.to_string(), "wide": f.size.wide, "tall": f.size.tall });
    let rows = spread::rows(&found.iter().map(|f| f.size).collect::<Vec<_>>());
    let series = shelf.series_of(work.id)?;
    let chosen = series.as_ref().map(|s| shelf.way(s)).transpose()?.flatten();
    let (before, after) = shelf.beside(work)?;
    Ok(json!({
        "title": work.title, "series": work.series, "series_id": series.map(|s| hex(&s.place)),
        "pages": found.iter().map(row).collect::<Vec<_>>(), "rows": rows,
        "way": way(chosen, work.leftward, &found).name(), "way_chosen": chosen.is_some(),
        "page": work.at.page, "done": work.at.done, "marks": shelf.marks_in(work)?,
        "before": before.as_ref().map(link), "after": after.as_ref().map(link)
    }))
}

pub(crate) fn read(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let work = work(a, &shelf)?;
    let page = a.number("page").map_or(u32::MAX, |n| u32::try_from(n).unwrap_or(u32::MAX));
    let at = if a.yes("off") { shelf.unread(&work)? } else { shelf.read_to(&work, page, a.yes("skipped"))? };
    let text = match (at.page, at.done) {
        (None, _) => format!("{} is unread again", work.title),
        (Some(_), true) => format!("You've read {}", work.title),
        (Some(page), false) => format!("You're on page {page} of {} in {}", work.pages, work.title),
    };
    Ok(Answer::new(json!({ "page": at.page, "pages": work.pages, "done": at.done }), text))
}

pub(crate) fn mark(a: &Asked) -> R<Answer> {
    let (shelf, off) = (a.shelf()?, a.yes("off"));
    let work = work(a, &shelf)?;
    let page = match a.number("page") {
        Some(n) => {
            u32::try_from(n).ok().filter(|n| *n > 0 && u64::from(*n) <= work.pages).ok_or("There's no such page")?
        }
        None => work.at.page.ok_or("Which page? You haven't started this one")?,
    };
    shelf.mark(&work, page, off)?;
    let text = format!("{} page {page} of {}", if off { "Took the mark off" } else { "Marked" }, work.title);
    Ok(Answer::new(json!({ "marks": shelf.marks_in(&work)? }), text))
}
pub(crate) fn marks(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let before = a.number("before").and_then(|n| i64::try_from(n).ok()).unwrap_or(i64::MAX);
    let all = shelf.marks(before, most)?;
    let row = |m: &crate::shelf::Mark| {
        let release = m.work.release.map(|p| p.to_string());
        json!({ "title": m.work.title, "series": m.work.series, "release": release, "page": m.page, "print": m.print.to_string() })
    };
    let line = |m: &crate::shelf::Mark| {
        let series = m.work.series.as_deref().map(|s| format!("{s}, ")).unwrap_or_default();
        format!("{series}{}, page {}\n", m.work.title, m.page)
    };
    let text = if all.is_empty() { "Nothing marked".into() } else { all.iter().map(line).collect::<String>() };
    let next = all.last().filter(|_| all.len() == most).map(|m| m.seen);
    let data = json!({ "marks": all.iter().map(row).collect::<Vec<_>>(), "next": next });
    Ok(Answer::new(data, text.trim_end().into()))
}

pub(crate) fn reading(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (all, sending) = (shelf.reading(most(a))?, sending(&shelf)?);
    let row = |(s, w): &(Series, Work)| {
        let mut row = one_series(s, &sending);
        row["now"] = link(w);
        row
    };
    let line = |(s, w): &(Series, Work)| {
        let page = w.at.page.map(|p| format!(", page {p} of {}", w.pages)).unwrap_or_default();
        format!("{}: {}{page}\n", s.title, w.title)
    };
    let text = if all.is_empty() { "Nothing started".into() } else { all.iter().map(line).collect::<String>() };
    Ok(Answer::new(json!({ "series": all.iter().map(row).collect::<Vec<_>>() }), text.trim_end().into()))
}

/// One series, for the page you see before you start reading.
pub(crate) fn about(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let names = shelf.called(&series)?;
    let of = |kind| names.iter().filter(|(k, _)| *k == kind).map(|(_, n)| n.as_str()).collect::<Vec<_>>();
    let now = shelf.now_in(&series)?;
    let mut data = one_series(&series, &sending(&shelf)?);
    data["blurb"] = series.blurb.as_str().into();
    data["also"] = of(Kind::Also).into();
    data["people"] = of(Kind::Person).into();
    data["tags"] = of(Kind::Tag).into();
    data["way"] = shelf.way(&series)?.map(Way::name).into();
    data["now"] = now.as_ref().map(link).into();
    let mut text = format!("{}, {}, {} read", series.title, many(series.works, "work"), series.done);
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
    Ok(Answer::new(json!({ "way": way.map(Way::name) }), format!("{} {text}", series.title)))
}
