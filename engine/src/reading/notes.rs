//! What you write, highlight or draw on a page. None of it is ever offered to a guest or an agent.
use super::work;
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    actions::{MOST, RELEASE},
    answers::most,
    find::{fold, marks},
    shelf::{Jot, Shelf, Work},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) const NOTE: Action = Action {
    name: "note",
    says: "Keep something on a page: a note, a highlight or a line you drew. The comic itself never changes",
    needs: &[
        RELEASE,
        may("page", Kind::Number, "The first is 1. The one you're on, unless you say"),
        may("id", Kind::Text, "One `id` from notes, to change it"),
        may("note", Kind::Text, "What you want to say"),
        may("quote", Kind::Text, "The words you highlighted"),
        may(
            "boxes",
            Kind::Text,
            "What to highlight: left, top, width and height, out of 10000 of the page, for each line",
        ),
        may("line", Kind::Text, "What you drew: across and down, out of 10000 of the page, for each point"),
        may("pen", Kind::Number, "How thick the line is, out of 10000 of the page's width"),
        may("off", Kind::Yes, "Take it away"),
    ],
    does: Does::Records,
    run: note,
};
pub(crate) const NOTES: Action = Action {
    name: "notes",
    says: "What you wrote, highlighted and drew, the latest first. In one chapter, it's by page",
    needs: &[
        may("release", Kind::Text, "Only what's in this chapter, all at once"),
        may("series", Kind::Text, "Only what's in this series. An id from series"),
        may("words", Kind::Text, "Only what has all these words in it, or in the name of its series or chapter"),
        may("before", Kind::Text, "Carry on from `next`"),
        MOST,
    ],
    does: Does::Looks,
    run: notes,
};

/// Everything's measured from the top left, out of this, so it fits the page at any size.
const WHOLE: u16 = 10_000;
/// How something you kept is written down. What a later Ferry adds is left alone until you change it.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Body {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) quote: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) boxes: Vec<[u16; 4]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) line: Vec<[u16; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pen: Option<u16>,
}
impl Body {
    /// Nothing, if it isn't one, or it's somewhere off the page.
    pub(crate) fn read(text: &str) -> Option<Body> {
        let body: Body = serde_json::from_str(text).ok()?;
        let inside = body.boxes.iter().all(|[x, y, w, h]| {
            u32::from(*x) + u32::from(*w) <= WHOLE.into()
                && u32::from(*y) + u32::from(*h) <= WHOLE.into()
                && *w > 0
                && *h > 0
        });
        let some = !body.note.is_empty() || !body.boxes.is_empty() || !body.line.is_empty();
        (inside && some && body.line.iter().flatten().all(|n| *n <= WHOLE)).then_some(body)
    }
}
/// Whole numbers in groups of `N`.
fn numbers<const N: usize>(text: &str) -> Option<Vec<[u16; N]>> {
    let all: Vec<u16> = text.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let (groups, rest) = all.as_chunks::<N>();
    rest.is_empty().then(|| groups.to_vec())
}

fn note(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let work = work(a, &shelf)?;
    let id = a.text("id").map(|id| id.parse::<i64>().map_err(|_| "`id` isn't from notes")).transpose()?;
    let page = match a.number("page") {
        Some(n) => {
            u32::try_from(n).ok().filter(|n| *n > 0 && u64::from(*n) <= work.pages).ok_or("There's no such page")?
        }
        None => work.at.page.unwrap_or(1),
    };
    if a.yes("off") {
        shelf.jot(&work, page, Some(id.ok_or("Which one? Give its `id` from notes")?), None)?;
        return Ok(Answer::new(json!({ "id": null }), "Taken away".into()));
    }
    // What isn't said stays as it was.
    let was =
        id.and_then(|id| shelf.jots_in(&work).ok()?.into_iter().find(|n| n.id == id)).and_then(|n| Body::read(&n.body));
    let mut body = was.unwrap_or_default();
    if let Some(note) = a.text("note") {
        body.note = note.trim().into();
    }
    if let Some(quote) = a.text("quote") {
        body.quote = quote.trim().into();
    }
    if let Some(boxes) = a.text("boxes") {
        body.boxes = numbers(boxes).ok_or("`boxes` needs four whole numbers for each")?;
    }
    if let Some(line) = a.text("line") {
        body.line = numbers(line).ok_or("`line` needs two whole numbers for each point")?;
        body.pen =
            Some(a.number("pen").and_then(|n| u16::try_from(n).ok()).filter(|n| (1..=1000).contains(n)).unwrap_or(40));
    }
    let text = serde_json::to_string(&body)?;
    Body::read(&text).ok_or("Say something, or choose a part of the page to highlight")?;
    let id = shelf.jot(&work, page, id, Some(&text))?;
    Ok(Answer::new(json!({ "id": id.to_string() }), format!("Kept on page {page} of {}", work.title)))
}
fn row(note: &Jot, body: &Body) -> Value {
    json!({
        "id": note.id.to_string(), "page": note.page, "note": body.note, "quote": body.quote, "boxes": body.boxes,
        "line": body.line, "pen": body.pen, "at": note.at
    })
}
/// What you kept in one chapter that this Ferry understands.
pub(crate) fn kept(shelf: &Shelf, work: &Work) -> R<Vec<(Jot, Body)>> {
    Ok(shelf.jots_in(work)?.into_iter().filter_map(|note| Body::read(&note.body).map(|body| (note, body))).collect())
}
fn said(page: u32, body: &Body) -> String {
    let what = match (body.quote.as_str(), body.note.as_str()) {
        ("", "") if body.line.is_empty() => "a highlight".into(),
        ("", "") => "a drawing".into(),
        ("", note) => note.into(),
        (quote, "") => format!("“{quote}”"),
        (quote, note) => format!("“{quote}” {note}"),
    };
    format!("page {page}: {what}\n")
}
/// What you typed, ready to look for. Something like ❤ or ? has no letters in it, so that's looked for as it is.
struct Words {
    all: String,
    spell: fn(&str) -> String,
}
impl Words {
    fn new(typed: &str) -> Words {
        let all = fold(typed);
        if all.is_empty() { Words { all: marks(typed), spell: marks } } else { Words { all, spell: fold } }
    }
    /// Whether all of them are in what you kept, or in the names of where it is.
    fn fit(&self, work: &Work, nickname: Option<&str>, note: &Jot) -> bool {
        self.all.is_empty()
            || Body::read(&note.body).is_some_and(|body| {
                let series = work.series.as_deref().unwrap_or("");
                let all = [&body.note, &body.quote, nickname.unwrap_or(""), series, &work.title].join(" ");
                let all = (self.spell)(&all);
                self.all.split_whitespace().all(|word| all.contains(word))
            })
    }
}
fn notes(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (mut rows, mut text, mut next) = (vec![], String::new(), None);
    if a.text("release").is_some() {
        for (note, body) in kept(&shelf, &work(a, &shelf)?)? {
            text += &said(note.page, &body);
            rows.push(row(&note, &body));
        }
    } else {
        let series = a.text("series").map(|_| super::series(a, &shelf)).transpose()?.map(|s| s.id);
        let words = Words::new(a.text("words").unwrap_or(""));
        let fits = |work: &Work, nickname: Option<&str>, note: &Jot| words.fit(work, nickname, note);
        let all = shelf.jots(a.text("before").unwrap_or(""), most(a), series, fits)?;
        next = all.last().filter(|_| all.len() == most(a)).map(|f| f.cursor.clone());
        for found in &all {
            let Some(body) = Body::read(&found.note.body) else { continue };
            let mut one = row(&found.note, &body);
            one["title"] = found.work.title.clone().into();
            one["label"] = found.work.label.clone().into();
            one["series"] = found.nickname.as_deref().or(found.work.series.as_deref()).into();
            one["release"] = found.work.release.map(|p| p.to_string()).into();
            one["print"] = found.print.to_string().into();
            text += &format!("{}, {}", found.work.title, said(found.note.page, &body));
            rows.push(one);
        }
    }
    if rows.is_empty() {
        let asked = ["series", "words"].iter().any(|name| a.text(name).is_some());
        text = if asked { "Nothing like that" } else { "Nothing written yet" }.into();
    }
    Ok(Answer::new(json!({ "notes": rows, "next": next }), text.trim_end().into()))
}

#[cfg(test)]
mod tests;
