//! Views: a name for a few filters, so you can come back to them. What's in one is worked out each time you look.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, many, unhex},
    entry::title,
    shelf::{Fact, Shelf, filter::Asks},
};
use serde_json::{Value, json};

pub(crate) const VIEWS: Action = Action {
    name: "views",
    says: "The views you kept: a name, what's in each, and how many series that is now",
    needs: &[],
    does: Does::Looks,
    run: views,
};
pub(crate) const VIEW: Action = Action {
    name: "view",
    says: "Keep a view, so you can come back to it, or change one. `series` with the same `where` lists what's in it",
    needs: &[
        may("id", Kind::Text, "The one to change, by its `id` from `views`. Without one, it's new"),
        may("where", Kind::Text, "What's in it, written as in `series`"),
        may("name", Kind::Text, "What to call it"),
        may("off", Kind::Yes, "Remove it. Nothing in it goes"),
    ],
    does: Does::Changes,
    run: view,
};
/// What there is to say about a view, besides what it's `called`, which a pile is too.
pub(crate) const WHAT: &str = "view";

struct View {
    id: Vec<u8>,
    says: String,
    called: String,
}
impl View {
    fn title(&self) -> &str {
        if self.called.is_empty() { &self.says } else { &self.called }
    }
    fn told(&self, shelf: &Shelf) -> R<Value> {
        let count = shelf.how_many(&Asks::read(&self.says))?;
        Ok(json!({ "id": hex(&self.id), "name": self.title(), "where": self.says, "count": count }))
    }
}
fn all(shelf: &Shelf) -> R<Vec<View>> {
    let one = |(id, says): (Vec<u8>, String)| {
        let called = shelf.said_of(&id, "called")?.unwrap_or_default();
        Ok(View { id, says, called })
    };
    let mut all = shelf.told_with(WHAT)?.into_iter().map(one).collect::<R<Vec<_>>>()?;
    all.sort_by_cached_key(|view| (view.title().to_lowercase(), view.id.clone()));
    Ok(all)
}
fn views(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let rows = all(&shelf)?.iter().map(|view| view.told(&shelf)).collect::<R<Vec<_>>>()?;
    let line = |row: &Value| format!("{} ({})\n  {}\n", word(row, "name"), row["count"], word(row, "where"));
    let text = if rows.is_empty() {
        "No views. `ferry view` keeps one".into()
    } else {
        rows.iter().map(line).collect::<String>()
    };
    Ok(Answer::new(json!({ "views": rows }), text.trim_end().into()))
}
fn word<'a>(row: &'a Value, name: &str) -> &'a str {
    row[name].as_str().unwrap_or("")
}
fn view(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let says = a.text("where").map(title);
    if let Some(says) = &says {
        let asks = Asks::read(says);
        if let Some(odd) = asks.odd.first() {
            return Err(odd.clone().into());
        }
        if asks.is_empty() {
            return Err("What's in it? Say `where`, such as `tag:horror is:new`".into());
        }
    }
    let change = shelf.begin()?;
    let id = match a.text("id") {
        Some(id) => unhex(id).filter(|id| id.len() == 16).ok_or("`id` isn't from `views`")?,
        None if says.is_none() => return Err("Say `where`, for a new view, or its `id`".into()),
        None => {
            let mut id = vec![0; 16];
            getrandom::fill(&mut id).map_err(|_| "couldn't make a view")?;
            id
        }
    };
    let old = all(&shelf)?.into_iter().find(|view| view.id == id);
    if says.is_none() && old.is_none() {
        return Err("There's no such view".into());
    }
    let mut facts = vec![];
    if a.yes("off") {
        facts.push((WHAT, String::new()));
    } else {
        facts.extend(says.map(|says| (WHAT, says)));
        facts.extend(a.text("name").map(|name| ("called", title(name))));
    }
    let at = shelf.tick()?;
    for (what, value) in facts {
        shelf.hear_one(&Fact { about: id.clone(), what: what.into(), spot: 0, value, at })?;
    }
    change.finish()?;
    let now = all(&shelf)?.into_iter().find(|view| view.id == id);
    let text = match (&now, &old) {
        (None, Some(old)) => format!("Removed {}", old.title()),
        (Some(now), _) => format!("{}: {}", now.title(), many(shelf.how_many(&Asks::read(&now.says))? as u64, "comic")),
        _ => "There's no such view".into(),
    };
    Ok(Answer::new(json!({ "view": now.map(|now| now.told(&shelf)).transpose()? }), text))
}

#[cfg(test)]
mod tests;
