//! Every word that's signed with a chapter. What's in the format is what's here, so nothing can be signed and not shown.
use super::Row;
use crate::R;
use ferry_core::format::{About, Release};
use serde_json::{Map, Value, json};

/// What a release says about itself besides its pages, as it'll be signed with the language and people you typed.
pub(super) fn says(release: &Release, lang: Option<&String>, people: Option<&Vec<String>>) -> R<Map<String, Value>> {
    let mut about = release.about.clone().unwrap_or_default();
    about.lang = lang.cloned().or(about.lang);
    about.people = people.cloned().or(about.people);
    let mut says = said(&about)?;
    says.insert("title".into(), json!(release.title));
    Ok(says)
}
fn said(about: &About) -> R<Map<String, Value>> {
    match serde_json::to_value(about)? {
        Value::Object(all) => Ok(all.into_iter().filter(|(_, said)| !said.is_null()).collect()),
        _ => Err("Ferry couldn’t read what this says about itself".into()),
    }
}
/// What to call each of them. One that's new in the format goes by its own name until somebody finds a better one.
fn called(field: &str) -> &str {
    match field {
        "chapter" => "Number",
        "volume" => "Volume",
        "name" => "Chapter names",
        "maker" => "Translated by",
        "lang" => "Language",
        "way" => "Direction",
        "date" => "Came out",
        "blurb" => "Summary",
        "also" => "Also called",
        "people" => "Made by",
        "tags" => "Tags",
        "note" => "What was fixed",
        "title" => "Title",
        other => other,
    }
}
/// Everything that goes with these chapters, each thing once. What a chapter's title says already isn't said again.
pub(super) fn all<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<Value> {
    let mut all: Vec<(String, Vec<String>)> = vec![];
    for row in rows {
        let note =
            row.out.as_ref().and_then(|(_, release)| release.note.clone()).map(|note| ("note".into(), json!(note)));
        for (field, said) in row.says.clone().into_iter().chain(note) {
            for one in match said {
                Value::Array(some) => some,
                one => vec![one],
            } {
                let text = match &one {
                    Value::String(text) if text == "rtl" && field == "way" => "Right to left".into(),
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                if text.is_empty()
                    || row.work.title.contains(&text) && matches!(&*field, "chapter" | "volume" | "name" | "title")
                {
                    continue;
                }
                match all.iter_mut().find(|(name, _)| *name == field) {
                    Some((_, had)) if had.contains(&text) => {}
                    Some((_, had)) => had.push(text),
                    None => all.push((field.clone(), vec![text])),
                }
            }
        }
    }
    all.into_iter().map(|(field, said)| json!({ "field": field, "what": called(&field), "said": said })).collect()
}
/// The chapters of each series, by its name, and exactly which ones they are.
pub(super) fn named(all: &[super::Out]) -> Vec<Value> {
    let mut by: Vec<(&str, Vec<&str>, Vec<String>)> = vec![];
    for one in all {
        let (series, title) = (one.item.series.as_deref(), one.item.title.as_deref().unwrap_or_default());
        let (series, release) = (series.unwrap_or_default(), one.item.release.to_string());
        match by.iter_mut().find(|(name, ..)| *name == series) {
            Some((_, titles, releases)) => {
                titles.push(title);
                releases.push(release);
            }
            None => by.push((series, vec![title], vec![release])),
        }
    }
    let told = |(series, titles, releases)| json!({ "title": series, "chapters": titles, "releases": releases });
    by.into_iter().map(told).collect()
}
