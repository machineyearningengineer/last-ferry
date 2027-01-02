//! The review, for somebody reading it in a terminal.
use super::{Review, State};
use crate::answers::many;
use serde_json::Value;

pub(super) fn told(seen: &Review, state: &State) -> String {
    let d = &seen.data;
    let list = |name: &str| {
        let all = d[name].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        if all.is_empty() { "not said".into() } else { all }
    };
    let mut text = format!(
        "{}\nPublisher: {} ({})\nLanguage: {}\nMade by: {}\n",
        seen.title,
        d["name"].as_str().unwrap_or("no name yet"),
        d["short"].as_str().unwrap_or_default(),
        list("lang"),
        list("people")
    );
    for (name, said) in [("About you", &state.about), ("Your links", &state.links.join(", "))] {
        if !said.is_empty() {
            text += &format!("{name}: {said}\n");
        }
    }
    let words =
        |all: &Value| all.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let all = |name: &str| d[name].as_array().cloned().unwrap_or_default();
    for one in all("said").iter().filter(|one| one["field"] != "lang" && one["field"] != "people") {
        text += &format!("{}: {}\n", one["what"].as_str().unwrap_or_default(), words(&one["said"]));
    }
    for (row, one) in seen.rows.iter().zip(all("chapters")) {
        let why = row.why.as_ref().map(|why| format!(". {why}")).unwrap_or_default();
        let stays = if row.state == "left" && one["out"] == true { ", and the one you published stays" } else { "" };
        text += &format!("  {}, {}, {}{stays}{why}\n", row.work.title, many(row.work.pages, "page"), row.state);
    }
    for (name, says) in [
        ("also", "This folder doesn’t have these yet, so they go in it too:"),
        ("stay", "These are private now, so they stay out of this folder:"),
    ] {
        let some = all(name);
        if !some.is_empty() {
            text += &format!("\n{says}\n");
        }
        for one in some {
            text += &format!("  {}: {}\n", one["title"].as_str().unwrap_or_default(), words(&one["chapters"]));
        }
    }
    if let Some(why) = d["why"].as_str() {
        return text + "\n" + why;
    }
    if let Some(unfit) = d["unfit"].as_str() {
        text += &format!("\n{unfit}\n");
    }
    if let Some(details) = d["details"].as_str() {
        text += &format!("\n{details}\n");
    }
    text + &format!(
        "\nAnybody with the folder or its link can read all of this, copy it and pass it on. It’s signed, so you can’t take it back from people who have it.\nTo publish it, add --check {}",
        d["check"].as_str().unwrap_or_default()
    )
}
