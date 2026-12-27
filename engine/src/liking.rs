//! Whether you liked a comic, and the tags you put on it.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    actions::SERIES,
    answers::{hex, many, most, unhex},
    reading,
    shelf::{
        Series, Shelf,
        liked::{self, Rating},
    },
};
use serde_json::json;

pub(crate) const RATE: Action = Action {
    name: "rate",
    says: "Say whether you liked a series. Only you see it",
    needs: &[SERIES, Need { name: "as", kind: Kind::Text, must: true, says: "loved, liked or no. none takes it back" }],
    does: Does::Changes,
    run: rate,
};
pub(crate) const TAG: Action = Action {
    name: "tag",
    says: "Put a tag on a series, or take one off, even one it came with. Only you see it, and no file changes",
    needs: &[
        Need { name: "tag", kind: Kind::Text, must: true, says: "One, or several with commas between them" },
        may("series", Kind::Text, "The `id` from the list of series. Or several, with commas between them"),
        may("pile", Kind::Text, "Everything in this pile, by its `id` from `piles`"),
        may("off", Kind::Yes, "Take it off"),
    ],
    does: Does::Changes,
    run: tag,
};
pub(crate) const TAGS: Action = Action {
    name: "tags",
    says: "Every tag on your shelf and how many series have it, the most used first",
    needs: &[may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise")],
    does: Does::Looks,
    run: tags,
};

fn rate(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = reading::series(a, &shelf)?;
    let rating = match a.text("as").unwrap_or("") {
        "none" => None,
        name => Some(Rating::read(name).ok_or("It's loved, liked, no or none")?),
    };
    let change = shelf.begin()?;
    shelf.rate(&series, rating)?;
    change.finish()?;
    let text = match rating {
        Some(rating) => format!("{}: {}", series.display(), rated(rating)),
        None => format!("{} has no rating", series.display()),
    };
    Ok(Answer::new(json!({ "rating": rating.map(Rating::name) }), text))
}
pub(crate) fn rated(rating: Rating) -> &'static str {
    match rating {
        Rating::Loved => "you loved it",
        Rating::Liked => "you liked it",
        Rating::No => "not for you",
    }
}

fn tag(a: &Asked) -> R<Answer> {
    let (shelf, off) = (a.shelf()?, a.yes("off"));
    let said = a.text("tag").unwrap_or("").split(',').filter(|tag| !tag.trim().is_empty());
    let tags: Vec<String> =
        said.map(liked::tag).collect::<Option<_>>().ok_or("A tag is a few words, up to 60 letters")?;
    if tags.is_empty() {
        return Err("Which tag?".into());
    }
    let change = shelf.begin()?;
    let all = selected(a, &shelf)?;
    let mut changed = vec![];
    for series in &all {
        let mut new = false;
        for tag in &tags {
            new |= shelf.tag(series, tag, off)?;
        }
        changed.extend(new.then(|| hex(&series.place)));
    }
    change.finish()?;
    let what = match all.as_slice() {
        [one] => one.title.clone(),
        _ => many(all.len() as u64, "comic"),
    };
    let text = format!("{} {} {what}", tags.join(", "), if off { "is off" } else { "is on" });
    // Undo is for the ones that didn't have it already.
    Ok(Answer::new(json!({ "tags": tags, "changed": changed }), text))
}

pub(crate) fn selected(a: &Asked, shelf: &Shelf) -> R<Vec<Series>> {
    let mut all: Vec<Series> = match (a.text("series"), a.text("pile")) {
        (Some(ids), None) => {
            let one = |id: &str| unhex(id.trim()).map(|place| shelf.series_at(&place)).transpose().map(Option::flatten);
            let all = ids.split(',').map(one).collect::<R<Option<Vec<_>>>>()?;
            all.ok_or("`series` isn't from the list of series")?
        }
        (None, Some(_)) => {
            let parts = crate::pile::one(a, shelf, "pile")?.all.into_iter().filter_map(|one| one.part);
            parts.map(|part| shelf.series_by(part)).collect::<R<Vec<_>>>()?.into_iter().flatten().collect()
        }
        _ => return Err("Say which `series`, or which `pile`".into()),
    };
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|series| seen.insert(series.id));
    Ok(all)
}

fn tags(a: &Asked) -> R<Answer> {
    let mut all = a.shelf()?.tags()?;
    all.truncate(most(a));
    let line = |(tag, n): &(String, u64)| format!("{tag} ({n})\n");
    let text = if all.is_empty() { "No tags".into() } else { all.iter().map(line).collect::<String>() };
    let row = |(tag, n): &(String, u64)| json!({ "tag": tag, "count": n });
    Ok(Answer::new(json!({ "tags": all.iter().map(row).collect::<Vec<_>>() }), text.trim_end().into()))
}

#[cfg(test)]
mod tests;
