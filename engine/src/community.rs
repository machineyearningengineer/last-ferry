//! Communities you start or were invited to. Whoever starts one keeps it, and members swap what's said with that Ferry over
//! the same private line that ferries copy on. Nobody finds one without a link.
mod actions;
mod call;
mod care;
mod host;
mod log;
mod members;
mod notes;
mod pace;
mod people;
mod swap;
use crate::{
    R,
    action::Asked,
    discussion::{Folder, tidy},
    disk,
};
pub(crate) use actions::{COMMUNITIES, COMMUNITY, END, INVITE, JOIN, LEAVE, LOOK, SYNC};
pub(crate) use care::{APPEAL, DISMISS, PACE, REPORT, REPORTS, in_words, pace_of};
use ferry_core::{Print, PublicKey, name};
pub(crate) use host::{Seat, answer};
pub(crate) use log::LOG;
pub(crate) use members::{back as let_back, end_all, hosting, ways};
pub(crate) use people::{MEMBERS, REMOVE};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
pub(crate) use swap::keep;

/// Every community you're in. Ones you joined have what lets you in beside them, so only you can read it.
const FILE: &str = "communities.json";
/// More than anybody can follow.
const MOST: usize = 200;

fn key(row: &Value, of: &str) -> Option<PublicKey> {
    row[of].as_str().and_then(PublicKey::read)
}
fn word<'a>(row: &'a Value, of: &str) -> &'a str {
    row[of].as_str().unwrap_or("")
}
/// A name somebody typed or sent, made safe to show. A blank one is no name.
pub(crate) fn called(said: &str) -> Option<String> {
    let said = tidy::name(said);
    // Cutting a long one short can leave half of something.
    (!said.is_empty()).then(|| tidy::name(&name::clean(&said)))
}
/// Whether a name in a list is this one, however an older Ferry wrote it down.
fn same(row: &Value, name: &str) -> bool {
    called(name).is_some_and(|name| called(word(row, "name")) == Some(name))
}
/// A name somebody types here, if there's nothing hidden in it.
fn typed(a: &Asked, need: &str) -> R<Option<String>> {
    Ok(a.text(need).map(tidy::typed).transpose()?.and_then(called))
}
const SHORT: &str = "Choose a name up to 40 characters";
/// One that others see beside what somebody says.
fn short(a: &Asked, need: &str) -> R<Option<String>> {
    let name = typed(a, need)?;
    if name.as_ref().is_some_and(|name| name.chars().count() > 40) { Err(SHORT.into()) } else { Ok(name) }
}
/// The name others see beside what you say. Until a host chooses one, it's what the community is called.
pub(crate) fn speaks(row: &Value) -> String {
    let name = if nameless(row) { word(row, "name") } else { word(row, "as") };
    tidy::name(&name.chars().take(40).collect::<String>())
}
/// Whether a host hasn't chosen that name yet.
pub(crate) fn nameless(row: &Value) -> bool {
    row["mine"] == true && word(row, "as").is_empty()
}
/// The first name a host comments with is theirs from then on.
pub(crate) fn name_host(home: &Path, community: PublicKey, name: &str) -> R<()> {
    set(home, community, |row| {
        if let Some(name) = called(name).filter(|_| nameless(row)) {
            row["as"] = json!(name);
        }
    })
}
/// The ones you're in.
fn rows(home: &Path) -> R<Vec<Value>> {
    Ok(every(home)?.into_iter().filter(here).collect())
}
fn here(row: &Value) -> bool {
    row["left"] != true
}
/// With the ones you've left, so the same link still lets you back in.
fn every(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of your communities", |row| {
        key(row, "community").is_some() && row["name"].is_string() && row["mine"].is_boolean()
    })
}
const CLOSED: &str = "what's kept here can't be read";
/// How it is in one of them.
struct Seen<'a> {
    state: &'a str,
    members: u64,
    waiting: usize,
    refused: usize,
}
/// One that can't be read says so, and never stops the others.
fn seen<'a>(home: &Path, community: PublicKey, row: &'a Value) -> Seen<'a> {
    let own = row["mine"] == true;
    let look = || -> R<(u64, (usize, usize))> {
        let members = if own { host::joined(home, community)? as u64 } else { 0 };
        notes::rows(home, community)?;
        Ok((members, Folder::managed(home, community)?.waiting()?))
    };
    let all = look().inspect_err(|e| eprintln!("ferry: a community can't be read: {e}"));
    let state = match word(row, "state") {
        _ if row["ended"] == true => "ended",
        "ended" => "ended",
        _ if all.is_err() => "unreadable",
        _ if own => "ok",
        "" => "never",
        state => state,
    };
    let (members, (waiting, refused)) = all.unwrap_or_default();
    Seen { state, members: if own { members } else { row["members"].as_u64().unwrap_or(0) }, waiting, refused }
}
/// Changes the list, one program at a time.
fn change<T>(home: &Path, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    disk::make(home)?;
    let _turn = disk::turn(home, FILE)?;
    let mut all = every(home)?;
    let done = how(&mut all)?;
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    Ok(done)
}
fn is(row: &Value, community: PublicKey) -> bool {
    key(row, "community") == Some(community)
}
pub(crate) fn find(home: &Path, community: PublicKey) -> R<Value> {
    let found = rows(home)?.into_iter().find(|row| is(row, community));
    found.ok_or_else(|| "You aren't in that community".into())
}
/// Writes down something about one community, if you're still in it.
fn set(home: &Path, community: PublicKey, how: impl FnOnce(&mut Value)) -> R<()> {
    change(home, |all| {
        if let Some(row) = all.iter_mut().find(|row| is(row, community)) {
            how(row);
        }
        Ok(())
    })
}
/// Which community somebody means, by its key, or by its name if only one is called that.
pub(crate) fn named(a: &Asked, need: &str) -> R<PublicKey> {
    let said = a.text(need).unwrap_or("").trim();
    if let Some(key) = PublicKey::read(said) {
        return Ok(key);
    }
    let all: Vec<_> = rows(a.home)?.into_iter().filter(|row| same(row, said)).collect();
    match all.as_slice() {
        [one] => key(one, "community").ok_or_else(|| "You aren't in that community".into()),
        [] => Err("You aren't in a community called that".into()),
        _ => Err("You're in more than one with that name. Use the long name that `ferry communities` shows".into()),
    }
}
/// One you started, and that hasn't ended.
fn mine(a: &Asked) -> R<(PublicKey, Value)> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    if row["mine"] != true {
        return Err("Only whoever started this community can do that".into());
    }
    if row["ended"] == true {
        return Err("This community has ended".into());
    }
    Ok((community, row))
}
/// Where what's said in it is kept.
pub(crate) fn dir(home: &Path, community: PublicKey) -> PathBuf {
    home.join("communities").join(Print::of(community.to_string().as_bytes()).to_string())
}

#[cfg(test)]
mod tests;
