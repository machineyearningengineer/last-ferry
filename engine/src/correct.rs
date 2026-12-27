//! Your corrections never go back in the file or in what Ferry signs.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    chapter,
    find::fold,
    reading,
};
use serde_json::json;

pub(crate) const CORRECT: Action = Action {
    name: "correct",
    says: "Change details or a chapter number on your own devices. The file stays as it was",
    needs: &[
        may("series", Kind::Text, "The series id. Give this or a release"),
        may("release", Kind::Text, "The release of one chapter"),
        may("title", Kind::Text, "Your title for the series or chapter"),
        may("number", Kind::Text, "Your chapter number, like 10.5"),
        may("cover", Kind::Text, "A page fingerprint from covers. Empty restores the original"),
        may("source", Kind::Text, "Local label for the source of the selected fields"),
        may("creator", Kind::Text, "The series creator or creators. Empty restores the original"),
        may("summary", Kind::Text, "The series summary, up to 500 bytes. Empty restores the original"),
        may("genres", Kind::Text, "Tags to add to this series, separated by commas"),
        may("reset", Kind::Yes, "Restore the original title and, for a chapter, the original number"),
    ],
    does: Does::Changes,
    run: correct,
};

pub(crate) fn title(text: &str) -> bool {
    text.len() <= 500 && text.chars().count() <= 200 && !text.chars().any(char::is_control) && !fold(text).is_empty()
}

fn correct(a: &Asked) -> R<Answer> {
    let reset = a.yes("reset");
    let (name, number) = (a.text("title").map(str::trim), a.text("number").map(str::trim));
    let by = a.text("creator").map(str::trim);
    let summary = a.text("summary").map(str::trim);
    let genres = a.text("genres");
    let details = a.text("cover").is_some() || by.is_some() || summary.is_some() || genres.is_some();
    if by.is_some_and(|s| !s.is_empty() && !title(s))
        || summary.is_some_and(|s| s.len() > 500 || s.chars().any(char::is_control))
    {
        return Err("Give the creator and summary on one line each, up to 500 bytes".into());
    }
    if reset == (name.is_some() || number.is_some() || details) {
        return Err("Give a title or a chapter number, or reset them".into());
    }
    if name.is_some_and(|n| !title(n)) {
        return Err("Give the title on one line, up to 200 letters and 500 bytes".into());
    }
    let n = number.map(|s| chapter::written_number(s).ok_or("Give a chapter number like 10 or 10.5")).transpose()?;
    let shelf = a.shelf()?;
    let change = shelf.begin()?;
    match (a.text("series"), a.text("release")) {
        (Some(_), None) if n.is_none() => {
            let series = reading::series(a, &shelf)?;
            let source = a.text("source").unwrap_or("Manual").trim();
            if !title(source) {
                return Err("Use a short source name".into());
            }
            let remember = |field: &str, value: &str| -> R<()> {
                let key = format!("details {} {field}", crate::answers::hex(&series.place));
                let row = json!({"source":source,"value":value});
                shelf.set(&key, &row.to_string())
            };
            if let Some(text) = by {
                remember("creator", text)?;
            }
            if let Some(text) = summary {
                remember("summary", text)?;
            }
            if let Some(text) = genres {
                remember("genres", text)?;
            }
            if reset || name.is_some() {
                remember("title", name.unwrap_or(""))?;
                shelf.rename(&series, name.unwrap_or(""))?;
            }
            shelf.personal_details(&series, by, summary)?;
            if let Some(cover) = a.text("cover") {
                shelf.pick_cover(&series, cover)?;
            }
            if let Some(genres) = genres {
                for (i, genre) in genres.split(',').enumerate() {
                    if i >= 12 {
                        return Err("Give up to 12 genres".into());
                    }
                    let tag = crate::shelf::liked::tag(genre).ok_or("Give a short name for each genre")?;
                    shelf.tag(&series, &tag, false)?;
                }
            }
        }
        (None, Some(_)) if !details => {
            let work = reading::work(a, &shelf)?;
            let same = work.same().ok_or("Wait for the chapter to be checked")?;
            if reset || name.is_some() {
                shelf.say(same.as_bytes(), "retitle", name.unwrap_or(""))?;
            }
            if reset || n.is_some() {
                let value = n.map(chapter::shown).unwrap_or_default();
                for edition in shelf.editions(&work)? {
                    if let Some(pages) = edition.same() {
                        shelf.say(pages.as_bytes(), "renumber", &value)?;
                    }
                }
            }
        }
        _ => return Err("Give a series for its title, or a release for a chapter".into()),
    }
    change.commit()?;
    let text = if reset { "Back to the original" } else { "Saved on your shelf" };
    Ok(Answer::new(json!({"reset": reset}), text.into()))
}

#[cfg(test)]
mod tests;

/// Keep local attribution out of signed catalogues. A changed value invalidates its old attribution.
pub(crate) fn sources(shelf: &crate::shelf::Shelf, data: &mut serde_json::Value) -> R<()> {
    let mut sources = json!({});
    for field in ["title", "creator", "summary", "genres"] {
        let key = format!("details {} {field}", data["id"].as_str().unwrap_or_default());
        let Some(raw) = shelf.own(&key)? else { continue };
        let row: serde_json::Value = serde_json::from_str(&raw)?;
        let value = row["value"].as_str().unwrap_or_default();
        if value.is_empty() {
            continue;
        }
        let matches = match field {
            "title" => data["title"] == value,
            "summary" => data["blurb"] == value,
            "creator" => data["people"].as_array().is_some_and(|p| p.iter().any(|n| n == value)),
            _ => {
                data["tags"].as_array().is_some_and(|tags| value.split(',').all(|t| tags.iter().any(|n| n == t.trim())))
            }
        };
        if matches {
            sources[field] = row["source"].clone();
        }
    }
    data["sources"] = sources;
    Ok(())
}
