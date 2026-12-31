//! Titles that nothing here is yet. They stand on the shelf by how far you are, like anything else.
use super::whose::STORY;
use crate::{
    R,
    action::Asked,
    find::fold,
    servers::Server,
    shelf::{Entry, LISTS, Shelf},
};
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

/// How far along one is, in the words the shelf uses. Paused and dropped ones are only in all of it.
fn stage(one: &Entry) -> &'static str {
    match (one.told("state"), one.told("upto")) {
        ("reading", _) => "reading",
        ("finished", _) => "read",
        ("want", _) | ("", "") => "new",
        ("", _) => "reading",
        _ => "other",
    }
}
struct Away {
    stage: &'static str,
    /// Where it is on a server you're connected to, if you've linked it there.
    at: Option<String>,
}
/// Which of what you remember they are, by its number in the list.
pub(super) struct Aways(BTreeMap<usize, Away>);
impl Aways {
    pub(super) fn read(a: &Asked, shelf: &Shelf, all: &[Entry], which: &BTreeMap<i64, usize>) -> R<Self> {
        let on: BTreeSet<String> = Server::all(a.home)?.into_iter().map(|one| one.id).collect();
        let said: BTreeMap<String, String> = shelf.own_under(STORY)?.into_iter().collect();
        let mut ats: BTreeMap<&str, &str> = BTreeMap::new();
        for (at, id) in &said {
            if at.split('.').next().is_some_and(|server| on.contains(server)) {
                ats.entry(id).or_insert(at);
            }
        }
        // What you're reading on a server is on the shelf already, by its name there.
        let (mut is, mut names, mut isnt) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (at, title) in a.text("online").unwrap_or("").lines().filter_map(|line| line.split_once('\t')) {
            match said.get(at).map(|id| (id, id.strip_prefix("not "))) {
                Some((_, Some(id))) => {
                    isnt.insert((fold(title), id));
                }
                Some((id, None)) => {
                    is.insert(id.as_str());
                    continue;
                }
                None => {}
            }
            names.insert(fold(title));
        }
        let here: BTreeSet<usize> = which.values().copied().collect();
        let mut out = BTreeMap::new();
        for (n, one) in all.iter().enumerate() {
            if one.off || here.contains(&n) || !matches!(one.told("entry"), "comic" | "book") {
                continue;
            }
            let ids: Vec<String> = one.every.iter().map(|id| crate::answers::hex(id)).collect();
            let name = fold(one.told("title"));
            let another = ids.iter().any(|id| isnt.contains(&(name.clone(), id.as_str())));
            // One that could be a series here is asked about there, and isn't shown twice.
            if ids.iter().any(|id| is.contains(id.as_str()))
                || (names.contains(&name) && !another)
                || shelf.could_be(one, which)?
            {
                continue;
            }
            let at = ids.iter().find_map(|id| ats.get(id.as_str())).map(|at| (*at).to_owned());
            out.insert(n, Away { stage: stage(one), at });
        }
        Ok(Self(out))
    }
    /// Whether it's one of them, and in the part that was asked for.
    pub(super) fn has(&self, n: usize, only: Option<&str>) -> bool {
        self.0.get(&n).is_some_and(|one| match only {
            None => true,
            Some("nocopy") => one.at.is_none(),
            Some(only) => one.stage == only,
        })
    }
    pub(super) fn at(&self, n: usize) -> Option<&str> {
        self.0.get(&n)?.at.as_deref()
    }
    /// How many there are in each part, whichever was asked for.
    pub(super) fn counts(&self) -> Value {
        let of = |only| self.0.keys().filter(|n| self.has(**n, Some(only))).count();
        json!({ "new": of("new"), "reading": of("reading"), "read": of("read"), "other": of("other"), "nocopy": of("nocopy") })
    }
}
/// What comes first: what changed last, or for these, what you're nearest to reading.
pub(super) fn order(one: &Entry, away: bool) -> Reverse<i64> {
    Reverse(match (away, stage(one)) {
        (true, "reading") => 3,
        (true, "new") => 2,
        (true, "other") => 1,
        (false, _) if one.at >= LISTS => one.at,
        _ => 0,
    })
}
