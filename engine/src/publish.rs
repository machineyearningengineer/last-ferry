//! Publishing a comic of your own: a signed folder that any web host can keep. Nothing is sent anywhere.
//!
//! The folder isn't your library. It only has what you chose to publish, and a shelf number of its own, so friends you
//! share with and people who read what you publish follow two different shelves with your one name.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{hex, many},
    chapter::tongue,
    disk, reading,
    shelf::{Series, Shelf},
    sign, web,
};
use choice::{Left, Out};
use ferry_core::{Print, PublicKey, format::Release};
use folder::Folder;
use mine::{Row, chapters, people, title};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

mod camera;
mod choice;
mod folder;
mod mine;
pub(crate) mod profile;
#[cfg(test)]
mod tests;
mod told;
mod words;
mod write;

pub(crate) const PUBLISH: Action = Action {
    name: "publish",
    says: "Publish a series of your own, as a signed folder for any web host. Without `check` it only shows what would be public",
    needs: &[
        Need { name: "series", kind: Kind::Text, must: true, says: "Its `id`, from the list of series" },
        may("to", Kind::Text, "The folder to publish to. Where you published last, unless you say otherwise"),
        may("title", Kind::Text, "What to call it"),
        may("lang", Kind::Text, "Its language, such as `en`"),
        may("people", Kind::Text, "Who made it, with a comma between them"),
        may(
            "leave",
            Kind::Text,
            "Chapters to leave out: their `line` or `same`, with a space between them. It remembers them, so without this it’s the ones from last time",
        ),
        may("check", Kind::Text, "What this said when you looked. It publishes exactly that"),
    ],
    does: Does::Keys,
    run: publish,
};

/// A folder on a network can't always be locked.
const ALONE: &str = "Ferry can’t lock that folder. Only publish to it from one device at a time.";

/// What's been published from this device. It's kept beside the key, because the folder may be on a host by now.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// The number this shelf goes by. Never the one friends see.
    shelf: Option<Print>,
    number: u64,
    about: String,
    links: Vec<String>,
    /// Its address on the web, as a [`crate::line::Place`] keeps it.
    at: String,
    /// The folder it went to last.
    to: String,
    /// What each series here was called there, by its folder.
    titles: BTreeMap<String, String>,
    /// What you left out, in every comic.
    left: Vec<Left>,
    all: Vec<Out>,
}
impl State {
    fn read(home: &Path) -> R<State> {
        match fs::read(home.join("published.json")) {
            Ok(raw) => {
                Ok(serde_json::from_slice(&raw)
                    .map_err(|e| format!("The list of what you published is damaged: {e}"))?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn keep(&self, home: &Path) -> R<()> {
        write::step()?;
        disk::secret(&home.join("published.json"), &serde_json::to_vec(self)?)
    }
    fn link(&self, by: PublicKey) -> Option<String> {
        (!self.at.is_empty()).then(|| web::link(&self.at, by))
    }
}

/// Everything that would be public.
struct Review {
    series: Series,
    title: String,
    rows: Vec<Row>,
    /// What's published already and goes along, because this folder doesn't have it.
    also: Vec<Out>,
    data: Value,
}
/// What a series is remembered by.
fn key(shelf: &Shelf, series: &Series) -> String {
    format!("{} {}", shelf.folder(), hex(&series.place))
}

/// Looks at a series as it would be published. Nothing is written, apart from signing what's new on your own shelf.
fn review(a: &Asked, shelf: &Shelf, state: &State, by: PublicKey, to: Option<&Folder>) -> R<Review> {
    let series = reading::series(a, shelf)?;
    let lang = match a.text("lang").map(str::trim).filter(|lang| !lang.is_empty()) {
        Some(lang) => {
            Some(tongue(lang).ok_or("Ferry doesn’t know that language. Use its short code, such as en or ja")?)
        }
        None => None,
    };
    let given = a.text("people").map(people);
    let leave = a.text("leave").map(|all| all.split_whitespace().map(Print::read).collect::<Option<BTreeSet<_>>>());
    if leave == Some(None) {
        return Err("`leave` takes the `line` or `same` of each chapter, from what this says when you look".into());
    }
    let leave = leave.flatten();

    let mut rows = chapters(shelf, &series, by, lang.as_ref(), given.as_ref())?;
    let (title, first) = title(a, shelf, state, &series, &rows)?;
    let listed = to.map_or(&state.all, |to| &to.listed);
    // Two files with the same pages are one chapter.
    let out = rows.iter().filter_map(|row| Some((&row.place, &row.out.as_ref()?.0)));
    let off: BTreeSet<Print> = out
        .filter(|(place, new)| choice::off(leave.as_ref(), &state.left, place, new))
        .map(|(_, new)| new.same)
        .collect();
    for row in &mut rows {
        if let Some((new, _)) = &mut row.out {
            new.item.series = Some(title.clone());
            row.state = choice::state(new, listed, off.contains(&new.same));
        }
    }
    let (also, stay) = match to {
        Some(to) => choice::carried(shelf, (&state.all, &state.titles), &to.listed, &rows, by)?,
        None => (vec![], vec![]),
    };
    let abouts: Vec<_> = rows.iter().filter_map(|row| row.out.as_ref()?.1.about.as_ref()).collect();
    let said = |of: fn(&ferry_core::format::About) -> Vec<String>| {
        let mut all: Vec<String> = vec![];
        for one in abouts.iter().flat_map(|about| of(about)) {
            if !all.contains(&one) {
                all.push(one);
            }
        }
        all
    };
    let was = (said(|a| a.lang.iter().cloned().collect()), said(|a| a.people.clone().unwrap_or_default()));
    let langs = lang.map_or_else(|| was.0.clone(), |lang| vec![lang]);
    let people = given.unwrap_or_else(|| was.1.clone());
    // You can publish new words about it with no new chapter.
    let reworded = was != (langs.clone(), people.clone())
        || state.titles.get(&key(shelf, &series)).is_some_and(|was| *was != title);
    let chapters: Vec<_> = rows
        .iter()
        .map(|row| {
            json!({
                "title": row.work.title, "pages": row.work.pages, "state": row.state,
                "release": row.work.release.map(|p| p.to_string()), "why": row.why,
                "same": row.out.as_ref().map(|(new, _)| new.same.to_string()),
                "line": row.out.as_ref().map(|(new, _)| new.line.to_string()),
                "out": row.out.as_ref().is_some_and(|(new, _)| listed.iter().any(|old| old.is(new))),
                "says": row.says, "note": row.out.as_ref().and_then(|(_, release)| release.note.clone()),
            })
        })
        .collect();
    let chosen = rows.iter().filter(|row| matches!(row.state, "new" | "changed")).filter_map(|row| row.out.as_ref());
    let ready = chosen.clone().count();
    let mut going: Vec<Release> = vec![];
    for out in also.iter().filter_map(|out| Some((out, to?))) {
        going.extend(out.1.release(shelf, &out.0.item)?.map(|(_, release)| release));
    }
    let details = camera::Details::of(shelf, chosen.map(|(_, release)| release).chain(&going));
    let mut why = None;
    if rows.iter().all(|row| row.out.is_none()) {
        why = Some(rows.iter().find_map(|row| row.why.clone()).unwrap_or("There’s nothing in it".into()));
    } else if shelf.is_private(&series)? {
        why = Some("This comic is private. Share it with friends first, then publish it".into());
    }
    let data = json!({
        "name": profile::name(shelf)?, "key": by.to_string(), "short": profile::short(&by.to_string()),
        "about": state.about, "links": state.links,
        "title": title, "lang": langs, "people": people,
        "said": words::all(rows.iter().filter(|row| row.state != "left")), "also": words::named(&also), "stay": words::named(&stay),
        "chapters": chapters, "ready": ready, "reworded": reworded, "first": first, "why": why,
        "details": details.says(), "link": state.link(by),
    });
    Ok(Review { series, title, rows, also, data })
}
/// The words that stand for everything in a review. If anything in it changed since, they're different.
fn code(data: &Value) -> R<String> {
    Ok(Print::of(&serde_json::to_vec(data)?).to_string().chars().take(16).collect())
}

fn publish(a: &Asked) -> R<Answer> {
    let (shelf, key) = (a.shelf()?, disk::key(a.home)?);
    let _turn = disk::turn(a.home, "published")?;
    sign::refresh(&shelf, a.home)?;
    let (by, mut state) = (key.public(), State::read(a.home)?);
    let (said, last) = (a.text("check"), state.to.clone());
    let to = a.text("to").unwrap_or(&last);
    // Nobody else may write to the folder from before it's read, so what you see is what's there.
    let dir = if to.is_empty() {
        Err("Say which folder to publish to, with `--to`".into())
    } else {
        folder::find(a, &shelf, &state, Path::new(to), &key, said.is_some())
    };
    if let Ok(dir) = &dir {
        dir.teach(&mut state);
    }
    let mut seen = review(a, &shelf, &state, by, dir.as_ref().ok())?;
    let check = code(&seen.data)?;
    // What you leave out is only ever remembered here, as soon as you say so and before anything that can fail. An app
    // needn't remember it too, and the next look knows, whatever became of this one.
    if a.text("leave").is_some() || said == Some(check.as_str()) {
        let mut kept = State::read(a.home)?;
        choice::remember(&mut kept.left, &seen.rows);
        kept.keep(a.home)?;
        state.left = kept.left;
    }
    let Some(said) = said else {
        seen.data["check"] = json!(check);
        seen.data["to"] = json!(Some(to).filter(|to| !to.is_empty()));
        seen.data["unfit"] = json!(dir.err().filter(|_| !to.is_empty()).map(|e| e.to_string()));
        let text = told::told(&seen, &state);
        return Ok(Answer::new(seen.data, text));
    };
    if let Some(why) = seen.data["why"].as_str() {
        return Err(why.into());
    }
    if said != check {
        return Err("Something changed since you looked. Look again before you publish".into());
    }
    let name = profile::name(&shelf)?.ok_or("Choose the name to publish under first: `ferry profile --name NAME`")?;
    let mut dir = dir?;
    // What you said goes into what's signed, so the chapters are signed again and looked at again.
    let lang = a.text("lang").and_then(tongue);
    shelf.say_of(&seen.series, lang, a.text("people").map(people))?;
    sign::refresh(&shelf, a.home)?;
    let now = review(a, &shelf, &state, by, Some(&dir))?;
    // Signing it again changed its line, so what you left out is remembered by the new one too.
    choice::remember(&mut state.left, &now.rows);
    let mut new = seen.also;
    new.extend(choice::agreed(&seen.rows, now.rows)?);
    let (added, total) = dir.add(a, &shelf, &mut state, &key, &name, new).map_err(write::denied)?;
    let called = self::key(&shelf, &seen.series);
    state.titles.retain(|other, title| *other == called || *title != seen.title);
    state.titles.insert(called, seen.title.clone());
    state.to = dir.at.display().to_string();
    state.keep(a.home)?;
    let link = state.link(by);
    let text = match &link {
        Some(link) => format!(
            "Published {} of {}. Put the folder on your web host again:\n{}\n\nThen anybody with this link can read it in Ferry:\n{link}",
            many(added as u64, "chapter"),
            seen.title,
            state.to
        ),
        None => format!(
            "Published {} of {} in {}\n\nPut everything in that folder on any web host. Then tell Ferry its address, and it gives you the link to send:\nferry profile --at https://YOUR.HOST/FOLDER/",
            many(added as u64, "chapter"),
            seen.title,
            state.to
        ),
    };
    let alone = dir.shared.then_some(ALONE);
    let text = alone.iter().fold(text, |text, alone| format!("{text}\n\n{alone}"));
    let data = json!({
        "to": state.to, "link": link, "added": added, "chapters": total, "title": seen.title, "at": state.at, "alone": alone,
    });
    Ok(Answer::new(data, text))
}
