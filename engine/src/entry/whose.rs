//! Which title a series is, here or on a server, and where that leaves you in it.
use super::*;
use crate::{action::Need, answers::many, chapter, shelf::short};

pub(crate) const WHOSE: Action = Action {
    name: "whose",
    says: "Which title you remember a series is, here or on a server, and how far you are in it. Linking them makes both go by one place. `maybe` only has the same name",
    needs: &[
        may("series", Kind::Text, "A series here, by its `id` from the list of series"),
        may("at", Kind::Text, "Or one on a server, by its `at` from browse"),
        may("title", Kind::Text, "What the server calls it"),
        may("id", Kind::Text, "It's this one, by its `id` from `remembered`"),
        may("not", Kind::Text, "It isn't this one"),
        Need {
            name: "finished",
            kind: Kind::Text,
            must: false,
            says: "The chapters you finished on the server, as it calls them, one on each line. Your place moves on if nothing is skipped",
        },
    ],
    does: Does::Changes,
    run: whose,
};

/// Links to a server are only known on this device, and its address is never written down: `at` is closed already.
pub(super) const STORY: &str = "story ";
fn kept_as(at: &str) -> String {
    format!("{STORY}{at}")
}
/// The number in what a server calls a chapter. What comes after the first dot is who made it, or a name.
pub(crate) fn number(title: &str, series: Option<&str>) -> Option<u32> {
    let first = title.split(" · ").next().unwrap_or(title);
    let told = chapter::read(first, series, None);
    told.number.filter(|_| told.only.is_empty())
}

fn whose(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (at, series) = (a.text("at"), a.text("series").map(|_| called(a, &shelf, "series")).transpose()?);
    let titled = match (&series, at) {
        (Some(series), None) => series.title.clone(),
        (None, Some(at)) if (1..=4000).contains(&at.len()) => a.text("title").unwrap_or("").into(),
        _ => return Err("Say which `series`, or where it is on a server with `at`".into()),
    };
    if series.is_some() && a.text("finished").is_some() {
        return Err("`finished` is for a server. Here, `read` says so".into());
    }
    let changes = ["id", "not", "finished"].iter().any(|name| a.text(name).is_some());
    let change = if changes { Some(shelf.begin()?) } else { None };
    let mut all = shelf.entries()?;
    let find = |all: &[Entry], name: &str| -> R<Option<usize>> {
        let Some(given) = a.text(name) else { return Ok(None) };
        let given = id(given)?;
        let n = all.iter().position(|one| !one.off && one.every.contains(&given));
        n.map(Some).ok_or_else(|| "You don't remember anything with that `id`".into())
    };
    let (is, isnt) = (find(&all, "id")?, find(&all, "not")?);
    let mut said = at.map(|at| shelf.own(&kept_as(at))).transpose()?.flatten().unwrap_or_default();
    if let Some(series) = &series {
        let tick = shelf.tick()?;
        if is.is_some() || isnt.is_some() {
            shelf.known(series)?;
        }
        if let Some(one) = isnt.and_then(|n| all.get(n)) {
            shelf.part(series, &one.every, tick)?;
            shelf.carry_place(series.id, true)?;
        }
        if let Some(one) = is.and_then(|n| all.get(n)) {
            let which = shelf.about_which(&all)?;
            if let Some(was) = which.get(&series.id).and_then(|n| all.get(*n)).filter(|was| was.id != one.id) {
                shelf.part(series, &was.every, tick)?;
                shelf.carry_place(series.id, true)?;
            }
            shelf.join(series, &one.id, tick)?;
            shelf.carry_on([one.id])?;
        }
    } else if let Some(at) = at {
        let one = |n: Option<usize>| n.and_then(|n| all.get(n)).map(|one| hex(&one.id));
        // What you said it isn't is written down too, or the same question would come back.
        if let Some(id) = one(isnt) {
            said = format!("not {id}");
        }
        if let Some(id) = one(is) {
            said = id;
        }
        if is.is_some() || isnt.is_some() {
            shelf.set(&kept_as(at), &said)?;
        }
    }
    let linked = |all: &[Entry]| -> R<Option<usize>> {
        Ok(match &series {
            Some(series) => shelf.about_which(all)?.get(&series.id).copied(),
            None => unhex(&said)
                .and_then(|id| Id::try_from(id).ok())
                .and_then(|id| all.iter().position(|one| !one.off && one.every.contains(&id))),
        })
    };
    let mut which = linked(&all)?;
    if let (Some(done), Some(n)) = (a.text("finished"), which)
        && let Some(one) = all.get(n)
        && let Some(to) = onward(written_number(one.told("upto")), done, &titled)
    {
        let tick = shelf.tick()?;
        shelf.note(&one.id, [("upto", 0, chapter::shown(to))], tick)?;
        if matches!(one.told("state"), "" | "want") {
            shelf.note(&one.id, [("state", 0, "reading".into())], tick)?;
        }
        shelf.carry_on([one.id])?;
        all = shelf.entries()?;
        which = linked(&all)?;
    }
    if let Some(change) = change {
        change.finish()?;
    }
    let name = fold(&titled);
    let maybe = all.iter().find(|one| {
        let no = one.every.iter().any(|id| said == format!("not {}", hex(id)));
        !one.off && !name.is_empty() && fold(one.told("title")) == name && !no
    });
    let maybe = match (which, &series, maybe) {
        (None, Some(series), Some(one)) => {
            let refused = one.every.iter().map(|id| shelf.refuses(id, series.id)).collect::<R<Vec<_>>>()?;
            (!refused.contains(&true)).then_some(one)
        }
        (None, None, maybe) => maybe,
        _ => None,
    };
    let row = |one: &Entry| {
        let some = |what: &str| Some(one.told(what)).filter(|text| !text.is_empty());
        // Whole thousandths, so nobody has to take a number apart to compare it.
        json!({ "id": hex(&one.id), "title": one.told("title"), "upto": some("upto"), "state": some("state"),
            "reached": written_number(one.told("upto")) })
    };
    let is = which.and_then(|n| all.get(n));
    let text = match (is, maybe) {
        (Some(one), _) => {
            let far = Some(one.told("upto")).filter(|far| !far.is_empty()).map(|far| format!(", up to {far}"));
            format!("{}{} [{}]", one.told("title"), far.unwrap_or_default(), short(&hex(&one.id)))
        }
        (None, Some(one)) => format!("Maybe {}. Say so with `--id {}`", one.told("title"), hex(&one.id)),
        _ => format!(
            "Nothing you remember. You remember {}",
            many(all.iter().filter(|one| !one.off).count() as u64, "thing")
        ),
    };
    Ok(Answer::new(json!({ "is": is.map(row), "maybe": maybe.map(row) }), text))
}
/// The last one you finished, if none is missing on the way there from where you were.
fn onward(from: Option<u32>, finished: &str, series: &str) -> Option<u32> {
    let mut all: Vec<u32> = finished.lines().take(5000).filter_map(|title| number(title, Some(series))).collect();
    all.sort_unstable();
    let was = from.unwrap_or(0);
    let mut far = was;
    for n in all {
        if n > far && n / 1000 <= far / 1000 + 1 {
            far = n;
        }
    }
    (far > was).then_some(far)
}
