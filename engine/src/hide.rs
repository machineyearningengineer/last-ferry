//! Keeping a series to yourself, and seeing what the people you invite see.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    actions::SERIES,
    answers::{hex, many, more, most},
    invite,
    reading::series,
    shelf::{Listed, Shelf},
    sign,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

pub(crate) const PRIVATE: Action = Action {
    name: "private",
    says: "Keep a series to yourself. Your own devices still see it, and nobody you invited can tell it's here",
    needs: &[SERIES, may("off", Kind::Yes, "Share it again, with everybody who may see this shelf")],
    does: Does::Keys,
    run: private,
};
pub(crate) const SHOWN: Action = Action {
    name: "shown",
    says: "What the people you invite can see, and what you keep private",
    needs: &[
        may("after", Kind::Text, "Carry on from the `next` in the last answer"),
        may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
    ],
    does: Does::Looks,
    run: shown,
};

/// What each private series is called.
fn hidden(shelf: &Shelf) -> R<Vec<(String, String)>> {
    let mut all: Vec<_> = shelf.private()?.into_iter().map(|s| (s.title, hex(&s.place))).collect();
    all.sort();
    Ok(all)
}
fn private(a: &Asked) -> R<Answer> {
    let (shelf, yes) = (a.shelf()?, !a.yes("off"));
    let (series, before) = (series(a, &shelf)?, hidden(&shelf)?);
    shelf.keep_private(&series, yes)?;
    // Signed now, so nobody is told the old list for a moment longer.
    sign::refresh(&shelf, a.home)?;
    let (now, after) = (shelf.is_private(&series)?, hidden(&shelf)?);
    // Others that went with it, either way.
    let (from, to) = if yes { (&before, &after) } else { (&after, &before) };
    let id = hex(&series.place);
    let also: Vec<_> = to.iter().filter(|one| one.1 != id && !from.contains(one)).map(|one| one.0.clone()).collect();
    let mut text = if now {
        format!(
            "{} is private. Your own devices still see it. Whoever copied it already keeps their copy",
            series.title
        )
    } else {
        let who = if invite::is_public(&shelf)? { "Anybody" } else { "Everybody you invite" };
        format!("{who} can see {} now", series.title)
    };
    if !also.is_empty() {
        write!(text, ". The same goes for {}: it has the same name, or some of the same chapters", also.join(", "))?;
    }
    Ok(Answer::new(json!({ "private": now, "also": also }), text))
}
fn shown(a: &Asked) -> R<Answer> {
    let (shelf, most, after) = (a.shelf()?, most(a), a.text("after").unwrap_or(""));
    // Made from what gets signed, so it can't say one thing while they see another.
    let (mut rows, mut at, mut seen) = (Vec::<(String, u64, i64)>::new(), HashMap::new(), HashSet::new());
    for Listed { item, part, chapter, .. } in shelf.items()?.into_iter().filter(|one| !one.private) {
        // Two editions are one chapter.
        if chapter.is_some_and(|chapter| !seen.insert(chapter)) {
            continue;
        }
        let n = *at.entry(part).or_insert(rows.len());
        match rows.get_mut(n) {
            Some(row) => row.1 += 1,
            None => rows.push((item.series.or(item.title).unwrap_or_default(), 1, part)),
        }
    }
    let (all, chapters) = (rows.len(), rows.iter().map(|row| row.1).sum::<u64>());
    let from = if after.is_empty() { 0 } else { after.parse().map_err(|_| "`after` isn't from the last answer")? };
    let page: Vec<_> = rows.into_iter().skip(from).take(most).collect();
    let next = Some(from.saturating_add(page.len())).filter(|n| *n < all && !page.is_empty()).map(|n| n.to_string());
    let (hidden, open) = (hidden(&shelf)?, invite::is_public(&shelf)?);
    let who = if open { "Anybody" } else { "Everybody you invite" };
    let mut text = format!("{who} can see {} series, {}\n", all, many(chapters, "chapter"));
    for (title, n, _) in &page {
        writeln!(text, "  {title} ({})", many(*n, "chapter"))?;
    }
    if !hidden.is_empty() {
        text += "Only you and your own devices can see\n";
        hidden.iter().try_for_each(|(title, _)| writeln!(text, "  {title}"))?;
    }
    let mut shows: Vec<Value> = vec![];
    for (title, n, part) in &page {
        shows.push(json!({ "title": title, "chapters": n, "id": shelf.place_of(*part)?.map(|place| hex(&place)) }));
    }
    let keeps: Vec<Value> = hidden.iter().map(|(title, id)| json!({ "title": title, "id": id })).collect();
    let data =
        json!({ "public": open, "series": shows, "all": all, "chapters": chapters, "private": keeps, "next": next });
    text += &more(&data["next"], false);
    Ok(Answer::new(data, text.trim_end().into()))
}
