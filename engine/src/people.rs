//! Whose shelves have been here, and how much of yours is on each.
use crate::{
    R,
    action::{Action, Answer, Asked, Does},
    answers::many,
    shelf::filter::{Filter, Key},
};
use serde_json::json;
use std::fmt::Write;

pub(crate) const PEOPLE: Action = Action {
    name: "people",
    says: "Whose shelves you've copied from or listed, and how many of your series each of them has. `series` with the `where` lists those",
    needs: &[],
    does: Does::Looks,
    run: people,
};

fn people(a: &Asked) -> R<Answer> {
    let all = a.shelf()?.people()?;
    let (mut rows, mut text) = (vec![], String::new());
    for one in &all {
        let alone = all.iter().filter(|other| other.is(&one.name)).count() == 1;
        let says = if alone { one.name.clone() } else { one.key.chars().take(12).collect() };
        let filter = Filter { key: Key::From, not: false, any: vec![says] }.text();
        writeln!(text, "{} ({})\n  {filter}", one.name, many(one.series.len() as u64, "comic"))?;
        rows.push(json!({ "key": one.key, "name": one.name, "yours": one.yours, "heard": one.heard, "count": one.series.len(), "where": filter }));
    }
    if rows.is_empty() {
        text = "Nobody yet. `ferry copy` brings somebody's shelf here".into();
    }
    Ok(Answer::new(json!({ "people": rows }), text.trim_end().into()))
}
