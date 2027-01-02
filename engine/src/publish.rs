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
    shelf::{Series, Shelf, Work},
    sign, web,
};
use ferry_core::{
    Print, PublicKey,
    format::{Item, Release},
    list,
    verdict::line,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

mod camera;
mod folder;
pub(crate) mod profile;
#[cfg(test)]
mod tests;
mod told;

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
            "Chapters to leave out: their `same`, with a space between them. The ones you left out last time, unless you say otherwise",
        ),
        may("check", Kind::Text, "What this said when you looked. It publishes exactly that"),
    ],
    does: Does::Keys,
    run: publish,
};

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
    /// What you left out, by its pages. Signing a chapter again gives it a new release, and its pages stay the same.
    left: BTreeSet<Print>,
    all: Vec<Out>,
}
/// One chapter that's been published.
#[derive(Clone, Serialize, Deserialize)]
struct Out {
    item: Item,
    line: Print,
    number: u64,
    /// What its pages are, together.
    same: Print,
}
impl Out {
    fn new(item: Item, release: &Release) -> Out {
        let ((_, line), (number, _)) = line(release, item.release);
        Out { item, line, number, same: crate::shelf::same(release.files.iter().map(|f| f.print)) }
    }
    /// Whether they're one chapter, or the same pages signed again with a newer key.
    fn is(&self, other: &Out) -> bool {
        self.line == other.line || self.same == other.same
    }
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
        disk::secret(&home.join("published.json"), &serde_json::to_vec(self)?)
    }
    fn link(&self, by: PublicKey) -> Option<String> {
        (!self.at.is_empty()).then(|| web::link(&self.at, by))
    }
}

/// A chapter in the review.
struct Row {
    work: Work,
    /// Nothing if it can be published.
    why: Option<String>,
    out: Option<(Out, Release)>,
    state: &'static str,
}
/// Everything that would be public.
struct Review {
    series: Series,
    title: String,
    rows: Vec<Row>,
    data: Value,
}

/// Why a chapter isn't yours to publish.
fn refused(shelf: &Shelf, series: &Series, work: &Work, by: PublicKey) -> R<Option<String>> {
    let me = by.to_string();
    let called = |key: &str| -> R<String> {
        Ok(profile::heard(shelf, key)?.map_or("somebody else".into(), |name| format!("“{name}”")))
    };
    if !work.here() {
        return Ok(Some("Its pages aren’t on this device".into()));
    }
    let pages = match work.same() {
        Some(same) => same,
        None => return Ok(Some("Ferry couldn’t sign it. Check its file".into())),
    };
    if let Some(server) = shelf.pages_from(series, &pages)? {
        let name = server.split_once(' ').map_or("a server", |(_, name)| name);
        return Ok(Some(format!("It came from {name}, an online server. You can only publish your own comics")));
    }
    let (signer, was) = work.signers();
    Ok(match signer {
        None => Some("Ferry couldn’t sign it. Check its file".into()),
        Some(signer) if signer != me => {
            Some(format!("It was published by {}. Only they can publish it", called(signer)?))
        }
        _ if !was.is_empty() && was != me => {
            Some(format!("It was changed from a chapter by {}, so it isn’t yours to publish", called(was)?))
        }
        _ => match shelf.mostly_by(work, &me)? {
            Some(other) => Some(format!("It has the same pages as a chapter by {}", called(&other)?)),
            None => None,
        },
    })
}

fn people(text: &str) -> Vec<String> {
    let all = text.split(',').filter_map(|one| profile::line(one, 100));
    all.take(20).collect()
}

/// Looks at a series as it would be published. Nothing is written, apart from signing what's new on your own shelf.
fn review(a: &Asked, shelf: &Shelf, state: &State, by: PublicKey) -> R<Review> {
    let series = reading::series(a, shelf)?;
    let key = format!("{} {}", shelf.folder(), hex(&series.place));
    let named = match a.text("title") {
        Some(title) => Some(profile::line(title, 200).ok_or("Give it a title")?),
        None => state.titles.get(&key).cloned(),
    };
    let title = named.unwrap_or_else(|| series.display().to_string());
    if state.titles.iter().any(|(other, called)| *other != key && *called == title) {
        return Err(format!("You’ve published another comic called “{title}”. Give this one another title").into());
    }
    let lang = match a.text("lang").map(str::trim).filter(|lang| !lang.is_empty()) {
        Some(lang) => {
            Some(tongue(lang).ok_or("Ferry doesn’t know that language. Use its short code, such as en or ja")?)
        }
        None => None,
    };
    let given = a.text("people").map(people);
    let leave = match a.text("leave") {
        Some(all) => all.split_whitespace().map(Print::read).collect::<Option<BTreeSet<_>>>(),
        None => Some(state.left.clone()),
    };
    let leave = leave.ok_or("`leave` takes the `same` of each chapter, from what this says when you look")?;

    let mut rows = vec![];
    for work in shelf.all_in(&series)? {
        let mut why = refused(shelf, &series, &work, by)?;
        let raw = work.release.filter(|_| why.is_none()).map(|print| shelf.release(&print)).transpose()?.flatten();
        let mut out = None;
        if let (Some(raw), Some(print)) = (raw, work.release) {
            let release: Release = list::open(&raw, by)?;
            let item = Item {
                from: by,
                release: print,
                title: Some(work.title.clone()),
                series: Some(title.clone()),
                label: None,
                date: None,
                docks: None,
            };
            out = Some((Out::new(item, &release), release));
        } else if why.is_none() {
            why = Some("Ferry couldn’t sign it. Check its file".into());
        }
        let state = match &out {
            None => "refused",
            Some((new, _)) => match state.all.iter().find(|old| old.is(new)) {
                Some(old) if old.item.release == new.item.release => "published",
                Some(old) if old.line == new.line && old.number > new.number => "published",
                Some(_) => "changed",
                None if leave.contains(&new.same) => "left",
                None => "new",
            },
        };
        rows.push(Row { work, why, out, state });
    }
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
    let reworded = was != (langs.clone(), people.clone()) || state.titles.get(&key).is_some_and(|was| *was != title);
    let blurb = said(|a| a.blurb.iter().cloned().collect()).into_iter().next().unwrap_or_default();
    let chapters: Vec<_> = rows
        .iter()
        .map(|row| {
            json!({
                "title": row.work.title, "pages": row.work.pages, "state": row.state,
                "release": row.work.release.map(|p| p.to_string()), "why": row.why,
                "same": row.out.as_ref().map(|(new, _)| new.same.to_string()),
            })
        })
        .collect();
    let chosen = rows.iter().filter(|row| matches!(row.state, "new" | "changed")).filter_map(|row| row.out.as_ref());
    let ready = chosen.clone().count();
    let details = camera::Details::of(shelf, chosen.map(|(_, release)| release));
    let mut why = None;
    if rows.iter().all(|row| row.out.is_none()) {
        why = Some(rows.iter().find_map(|row| row.why.clone()).unwrap_or("There’s nothing in it".into()));
    } else if shelf.is_private(&series)? {
        why = Some("This comic is private. Share it with friends first, then publish it".into());
    }
    let data = json!({
        "name": profile::name(shelf)?, "key": by.to_string(), "short": profile::short(&by.to_string()),
        "about": state.about, "links": state.links,
        "title": title, "lang": langs, "people": people, "blurb": blurb,
        "tags": said(|a| a.tags.clone().unwrap_or_default()), "makers": said(|a| a.maker.iter().cloned().collect()),
        "chapters": chapters, "ready": ready, "reworded": reworded, "first": !state.titles.contains_key(&key), "why": why,
        "details": details.says(), "link": state.link(by),
    });
    Ok(Review { series, title, rows, data })
}
/// What you saw and said yes to, as it is once it's signed again. A chapter that arrived since then waits for the next look.
fn agreed(saw: &[Row], now: Vec<Row>) -> Vec<(Out, Release)> {
    let yes = saw.iter().filter(|row| row.state != "left").filter_map(|row| Some(row.out.as_ref()?.0.same));
    let yes: BTreeSet<Print> = yes.collect();
    now.into_iter().filter_map(|row| row.out).filter(|(new, _)| yes.contains(&new.same)).collect()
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
    let mut seen = review(a, &shelf, &state, by)?;
    let (check, last) = (code(&seen.data)?, state.to.clone());
    let to = a.text("to").unwrap_or(&last);
    let Some(said) = a.text("check") else {
        seen.data["check"] = json!(check);
        seen.data["to"] = json!(Some(to).filter(|to| !to.is_empty()));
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
    if to.is_empty() {
        return Err("Say which folder to publish to, with `--to`".into());
    }
    // The folder comes first, so one that can't be used changes nothing.
    let mut dir = folder::find(a, &shelf, Path::new(to), Path::new(&last), &key, &name)?;
    // What you said goes into what's signed, so the chapters are signed again and looked at again.
    let lang = a.text("lang").and_then(tongue);
    shelf.say_of(&seen.series, lang, a.text("people").map(people))?;
    sign::refresh(&shelf, a.home)?;
    let new = agreed(&seen.rows, review(a, &shelf, &state, by)?.rows);
    for (row, same) in seen.rows.iter().filter_map(|row| Some((row, row.out.as_ref()?.0.same))) {
        if row.state == "left" {
            state.left.insert(same)
        } else {
            state.left.remove(&same)
        };
    }
    let (added, total) = dir.add(a, &shelf, &mut state, &key, &name, new)?;
    state.titles.insert(format!("{} {}", shelf.folder(), hex(&seen.series.place)), seen.title.clone());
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
    let data =
        json!({ "to": state.to, "link": link, "added": added, "chapters": total, "title": seen.title, "at": state.at });
    Ok(Answer::new(data, text))
}
