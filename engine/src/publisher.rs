//! Who published a comic, for whoever reads it: what they say about themselves, and what else of theirs there is.
//!
//! A name isn't proof. Only the key is, so the start of it is always shown, and anybody else here with that name is too.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, many},
    disk,
    find::plain,
    known,
    publish::profile::{heard, line, short, shown},
    reading,
    shelf::Shelf,
    theirs,
};
use ferry_core::{PublicKey, name::clean};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

pub(crate) const PUBLISHER: Action = Action {
    name: "publisher",
    says: "Who published a comic, and what else of theirs there is. Say one of these",
    needs: &[
        may("release", Kind::Text, "A chapter"),
        may("series", Kind::Text, "A series"),
        may("key", Kind::Text, "Their public key"),
    ],
    does: Does::Looks,
    run: publisher,
};
/// The most titles to show of what isn't here.
const MORE: usize = 200;

/// Everybody who signed something in a series, whoever signed the most first.
fn signers(a: &Asked, shelf: &Shelf) -> R<Vec<String>> {
    if let Some(key) = a.text("key") {
        return Ok(vec![PublicKey::read(key).ok_or("That isn’t a publisher’s key")?.to_string()]);
    }
    let works = match a.text("release") {
        Some(_) => vec![reading::work(a, shelf)?],
        None => shelf.all_in(&reading::series(a, shelf)?)?,
    };
    let mut all = BTreeMap::<String, usize>::new();
    for work in &works {
        if let (Some(by), _) = work.signers() {
            *all.entry(by.into()).or_default() += 1;
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    Ok(all.into_iter().map(|(by, _)| by).collect())
}

fn publisher(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let all = signers(a, &shelf)?;
    let Some(key) = all.first() else {
        return Ok(Answer::new(json!({ "key": null }), "Nobody has signed it yet".into()));
    };
    let by = PublicKey::read(key).ok_or("That isn’t a publisher’s key")?;
    let me = if a.home.join("key").exists() { disk::key(a.home)?.public().to_string() } else { String::new() };
    let told = theirs::profile(a.home, by);
    let named = |one: &str| -> R<String> {
        if one == me {
            return Ok(shelf.own("name")?.and_then(|name| line(&name, 100)).unwrap_or_default());
        }
        let signed = PublicKey::read(one).and_then(|by| theirs::profile(a.home, by)).and_then(|p| line(&p.name, 100));
        Ok(match signed {
            Some(name) => name,
            None => heard(&shelf, one)?.unwrap_or_default(),
        })
    };
    let name = named(key)?;
    // Everybody whose name is known here, and you. Two can have one name, and then only the key tells them apart.
    let mut others: Vec<String> = shelf.own_under("heard ")?.into_iter().map(|(other, _)| other).collect();
    others.push(me.clone());
    let mut alike = vec![];
    for other in others.iter().filter(|other| !other.is_empty() && *other != key) {
        let called = named(other)?;
        if !name.is_empty() && plain(&called) == plain(&name) {
            alike.push(json!({ "key": other, "short": short(other), "name": called, "yours": *other == me }));
        }
    }
    let here = shelf.published_by(key)?;
    let cached = theirs::cached(a.home, by);
    let had: HashSet<_> = here
        .iter()
        .map(|s| shelf.all_in(s))
        .collect::<R<Vec<_>>>()?
        .into_iter()
        .flatten()
        .filter_map(|w| w.release)
        .collect();
    let mut more = BTreeMap::<String, usize>::new();
    for item in cached.iter().filter(|item| item.from == by && !had.contains(&item.release)) {
        let title = item.series.as_deref().or(item.title.as_deref()).unwrap_or("A chapter");
        *more.entry(clean(title)).or_default() += 1;
    }
    let link = known::askable(a.home, None)?.into_iter().find(|to| to.by == by && to.plain).map(|to| to.link());
    let (about, links) = told.as_ref().map_or_else(Default::default, |p| shown(p.about.as_deref(), &p.links));
    let mut text = format!("{} ({})", if name.is_empty() { "No name" } else { &name }, short(key));
    for said in [&about, &links.join("\n")].into_iter().filter(|said| !said.is_empty()) {
        text += &format!("\n{said}");
    }
    for other in &alike {
        text += &format!("\nSomebody else here is called that too: {}", other["short"].as_str().unwrap_or_default());
    }
    for s in &here {
        text += &format!("\n  {}, {}", s.display(), many(s.chapters, "chapter"));
    }
    for (title, n) in more.iter().take(MORE) {
        text += &format!("\n  {title}, {}, not here", many(*n as u64, "chapter"));
    }
    let row = |s: &crate::shelf::Series| json!({ "id": hex(&s.place), "title": s.display(), "chapters": s.chapters, "cover": s.cover.map(|c| c.to_string()) });
    let here: Vec<Value> = here.iter().map(row).collect();
    let more: Vec<Value> = more.iter().take(MORE).map(|(title, n)| json!({ "title": title, "chapters": n })).collect();
    let also = all
        .iter()
        .skip(1)
        .map(|one| Ok(json!({ "key": one, "short": short(one), "name": named(one)? })))
        .collect::<R<Vec<_>>>()?;
    let data = json!({
        "key": key, "short": short(key), "name": name, "yours": *key == me, "about": about, "links": links,
        "alike": alike, "also": also, "here": here, "more": more, "link": link,
    });
    Ok(Answer::new(data, text))
}
