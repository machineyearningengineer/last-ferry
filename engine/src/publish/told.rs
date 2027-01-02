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
    for (name, says) in [("tags", "Tags"), ("makers", "Translated by")] {
        if list(name) != "not said" {
            text += &format!("{says}: {}\n", list(name));
        }
    }
    if let Some(blurb) = d["blurb"].as_str().filter(|blurb| !blurb.is_empty()) {
        text += &format!("Summary: {blurb}\n");
    }
    for row in &seen.rows {
        let why = row.why.as_ref().map(|why| format!(". {why}")).unwrap_or_default();
        text += &format!("  {}, {}, {}{why}\n", row.work.title, many(row.work.pages, "page"), row.state);
    }
    if let Some(why) = d["why"].as_str() {
        return text + "\n" + why;
    }
    if let Some(details) = d["details"].as_str() {
        text += &format!("\n{details}\n");
    }
    text + &format!(
        "\nAnybody with the folder or its link can read all of this, copy it and pass it on. It’s signed, so you can’t take it back from people who have it.\nTo publish it, add --check {}",
        d["check"].as_str().unwrap_or_default()
    )
}
