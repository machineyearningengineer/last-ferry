//! Who was invited to the communities you started. It's never in the list of guests: an older Ferry turns away a list with
//! rows it doesn't know, and a member is never a guest.
use super::{called, is, key, notes, same, word};
use crate::{R, answers::now, discussion::Folder, disk, way::Way};
use ferry_core::{Print, PublicKey, http::Caller};
use ferry_discussion::Decision;
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

const FILE: &str = "members.json";
/// Enough for anybody. Each one is tried whenever somebody comes in.
const MOST: usize = 500;

pub(super) fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of who you've invited to your communities", |row| {
        key(row, "community").is_some() && row["name"].is_string() && print(row).is_some()
    })
}
fn print(row: &Value) -> Option<Print> {
    row["key"].as_str().and_then(Print::read)
}
pub(super) fn change<T>(home: &Path, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    let _turn = disk::turn(home, FILE)?;
    let mut all = rows(home)?;
    let done = how(&mut all)?;
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    Ok(done)
}
/// Whether an invitation still lets somebody in.
pub(super) fn live(row: &Value) -> bool {
    row["ended"] != true
}
pub(super) fn of(home: &Path, community: PublicKey) -> R<Vec<Value>> {
    Ok(rows(home)?.into_iter().filter(|row| is(row, community) && live(row)).collect())
}
/// Everybody with an invitation here. One that ended is only told that, so its way has no scope. Then a line that was open
/// before it ended stops too.
pub(crate) fn ways(home: &Path) -> R<Vec<Way>> {
    let way = |row: &Value| {
        let mut way = Way::new(Caller::Member, print(row)?);
        way.scope = key(row, "community").filter(|_| live(row)).map(|c| Print::of(c.to_string().as_bytes()));
        Some(way)
    };
    Ok(rows(home)?.iter().filter_map(way).collect())
}
/// Whether anybody may come for a community of yours.
pub(crate) fn hosting(home: &Path) -> R<bool> {
    Ok(rows(home)?.iter().any(live))
}
/// Forgets them all, as after a theft, and says whether there were any. It works even if the list can't be read.
pub(crate) fn end_all(home: &Path) -> R<bool> {
    let at = home.join(FILE);
    if fs::symlink_metadata(&at).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return Ok(false);
    }
    let _turn = disk::turn(home, FILE)?;
    let any = rows(home).map_or(true, |all| !all.is_empty());
    if rows(home).is_err() {
        fs::rename(&at, disk::free_name(home, "members-damaged.json"))?;
    } else {
        disk::secret(&at, b"[]")?;
    }
    Ok(any)
}
pub(super) fn one(home: &Path, way: Print) -> R<Option<Value>> {
    Ok(rows(home)?.into_iter().find(|row| print(row) == Some(way)))
}
/// Does something while an invitation still works. Nobody can end it until that's done, so it has to be quick.
pub(super) fn during<T>(home: &Path, way: Print, how: impl FnOnce(&Value) -> R<T>) -> R<Option<T>> {
    let _turn = disk::turn(home, FILE)?;
    rows(home)?.iter().find(|row| print(row) == Some(way) && live(row)).map(how).transpose()
}
/// Changes one invitation, if it still works.
pub(super) fn with<T>(home: &Path, way: Print, how: impl FnOnce(&mut Value) -> R<T>) -> R<Option<T>> {
    change(home, |all| all.iter_mut().find(|row| print(row) == Some(way) && live(row)).map(how).transpose())
}
/// Something to call one member or one unused link by, that stays the same. What's in the list lets somebody in, so it's
/// never that.
pub(super) fn id(row: &Value) -> String {
    whose(row).map_or_else(|| link(row), |by| by.to_string())
}
/// Who uses it, or the only one who could.
fn whose(row: &Value) -> Option<PublicKey> {
    key(row, "by").or_else(|| key(row, "for"))
}
fn link(row: &Value) -> String {
    Print::of(word(row, "key").as_bytes()).to_string()
}
/// Every writer among these, once.
pub(super) fn writers<'a>(some: impl IntoIterator<Item = &'a Value>) -> BTreeSet<PublicKey> {
    some.into_iter().filter_map(|row| key(row, "by")).collect()
}
fn which(name: &str) -> String {
    format!("More than one person joined as {name}. Say which one, with the id that community-members shows")
}
/// Makes room for one more way in, and says whose it is. With an id it only fits that member. A name can be anybody's,
/// because whoever took the last link may not have been them. `again` ends a link nobody has used and makes another. It never
/// touches one that somebody has, so it's safe if they joined a moment ago. Answers their name and their id.
pub(super) fn add(home: &Path, community: PublicKey, said: &str, way: Print, again: bool) -> R<(String, String)> {
    change(home, |all| {
        let ours = |row: &Value| is(row, community) && live(row);
        let (name, only) = match all.iter().find(|row| ours(row) && (id(row) == said || link(row) == said)) {
            Some(row) => (word(row, "name").to_string(), Some(whose(row))),
            // An id that isn't here any more is never a name.
            None if Print::read(said).is_some() || PublicKey::read(said).is_some() => {
                return Err("That link or that person isn't in this community any more".into());
            }
            None => (said.to_string(), None),
        };
        let theirs = |row: &Value| ours(row) && same(row, &name);
        let joined = writers(all.iter().filter(|row| theirs(row))).len();
        if only.is_none() && joined > 1 {
            return Err(which(&name).into());
        }
        if !again && (only == Some(None) || joined == 0 && all.iter().any(theirs)) {
            return Err(format!(
                "{name} has a link already that nobody has used. Ask for it again to end that one and make another"
            )
            .into());
        }
        // One that was never used is no good any more.
        let only = only.flatten();
        let unused = |row: &Value| theirs(row) && key(row, "by").is_none() && key(row, "for") == only;
        all.iter_mut().filter(|row| unused(row)).for_each(|row| row["ended"] = json!(true));
        // However many links somebody has, they're one person, and another one for them takes up no room.
        let some: Vec<_> = all.iter().filter(|row| live(row)).collect();
        let names: BTreeSet<_> = some
            .iter()
            .filter(|row| row["by"].is_string())
            .map(|row| (word(row, "community"), called(word(row, "name"))))
            .collect();
        let spare =
            |row: &Value| row["by"].is_null() && names.contains(&(word(row, "community"), called(word(row, "name"))));
        let people: BTreeSet<_> =
            some.iter().filter(|row| !spare(row)).map(|row| (word(row, "community"), id(row))).collect();
        if joined == 0 && people.len() >= MOST {
            return Err(format!("You've invited {MOST} people already. Remove somebody first").into());
        }
        // The oldest that ended are forgotten, so the list can't grow for ever.
        while all.len() >= 2 * MOST {
            let old =
                all.iter().position(|row| !live(row)).ok_or("You've made too many links. Remove somebody first")?;
            all.remove(old);
        }
        let row = json!({
            "community": community.to_string(), "name": name, "made": now(), "key": way.to_string(), "by": null,
            "for": only.map(|by| by.to_string()),
        });
        let id = id(&row);
        all.push(row);
        Ok((name, id))
    })
}
/// Somebody who can't come in any more.
#[derive(Debug)]
pub(super) struct Gone {
    pub(super) name: String,
    pub(super) by: Option<PublicKey>,
    /// Links with the same name that somebody else could still use.
    pub(super) unused: usize,
    /// The last decision there was when each way in was ended, until the ban that says so is written down.
    owes: Vec<Value>,
}
/// Ended because somebody was removed, so letting them back opens it again.
pub(super) fn put_out(row: &mut Value) {
    if live(row) {
        (row["ended"], row["out"]) = (json!(true), json!(now()));
    }
}
/// Opens what ended when this writer was removed, and says whether they have a way in now.
pub(crate) fn back(home: &Path, community: PublicKey, by: PublicKey) -> R<bool> {
    change(home, |all| {
        let theirs = |row: &Value| is(row, community) && belongs(row, Some(by));
        for row in all.iter_mut().filter(|row| row["out"].is_u64() && theirs(row)) {
            (row["ended"], row["out"], row["owes"]) = (json!(false), Value::Null, Value::Null);
        }
        Ok(all.iter().any(|row| live(row) && theirs(row)))
    })
}
/// When this writer first joined, and the name the host gave them last. Links that ended count too.
pub(super) fn known(all: &[Value], community: PublicKey, by: PublicKey) -> (Option<u64>, Option<String>) {
    let theirs = || all.iter().filter(|row| is(row, community) && key(row, "by") == Some(by));
    // One from before this was written down joined long ago.
    let since = theirs().map(|row| row["since"].as_u64()).min().flatten();
    (since, theirs().next_back().map(|row| word(row, "name").to_string()))
}
/// Ends one person's invitation and every other one they use. Somebody whose invitation ended already is found again, so it
/// can be done twice.
pub(super) fn end(home: &Path, community: PublicKey, said: &str, last: &str) -> R<Gone> {
    change(home, |all| {
        let ours: Vec<_> = all.iter().filter(|row| is(row, community)).collect();
        let back = writers(ours.iter().copied().filter(|row| live(row)));
        let known = ours.iter().any(|row| id(row) == said || link(row) == said);
        let meant = |row: &&Value| if known { id(row) == said || link(row) == said } else { same(row, said) };
        // Somebody who was let back in has nothing to do with what ended before.
        let past = |row: &&Value| !live(row) && key(row, "by").is_none_or(|by| !back.contains(&by));
        let mut some: Vec<_> = ours.iter().copied().filter(|row| live(row)).filter(meant).collect();
        if some.is_empty() {
            some.extend(ours.iter().copied().filter(past).rfind(meant));
        }
        let who = writers(some.iter().copied());
        if who.len() > 1 {
            return Err(which(said).into());
        }
        let found = some.first().ok_or_else(|| format!("Nobody called {said} is in this community"))?;
        let (name, by) = (word(found, "name").to_string(), who.into_iter().next());
        let keys: BTreeSet<_> = some.iter().filter_map(|row| print(row)).collect();
        for row in all.iter_mut().filter(|row| is(row, community)) {
            if print(row).is_some_and(|key| keys.contains(&key)) || belongs(row, by) {
                // Written down with it, so a removal that stops here is finished when it's done again.
                if live(row) && by.is_some() {
                    row["owes"] = json!(last);
                }
                put_out(row);
            }
        }
        let owes = all.iter().filter(|row| is(row, community) && belongs(row, by) && !row["owes"].is_null());
        let owes = owes.map(|row| row["owes"].clone()).collect();
        let unused = |row: &&Value| is(row, community) && live(row) && same(row, &name) && whose(row).is_none();
        Ok(Gone { unused: all.iter().filter(unused).count(), name, by, owes })
    })
}
/// Whether this is a way in for this writer, used or not.
fn belongs(row: &Value, by: Option<PublicKey>) -> bool {
    by.is_some() && whose(row) == by
}
/// Ends what somebody uses, hides what they said, and ends it again. Until they're banned, another link they hold lets
/// them back in. Only ever that one writer, because somebody else may have the same name. `hide` hears whether a way in was
/// ended, because that's a decision of its own even if they were banned before.
pub(super) fn remove(
    home: &Path,
    community: PublicKey,
    said: &str,
    hide: impl Fn(&str, PublicKey, bool) -> R<()>,
) -> R<Gone> {
    let (all, policy) = Folder::managed(home, community)?.record()?;
    let gone = end(home, community, said, &all.last().map(|(id, _)| id.to_string()).unwrap_or_default())?;
    if let Some(by) = gone.by {
        // It may have stopped after the ban was written down. That one counts, so undoing it is enough to let them back.
        let since = |owed: &Value| match owed.as_str() {
            Some("") => Some(0),
            Some(last) => all.iter().position(|(id, _)| id.to_string() == last).map(|at| at + 1),
            None => None,
        };
        let bans = |(id, d): &(Print, Decision)| d.action == "ban" && notes::against(d, by) && policy.stands(*id);
        let said = |owed: &Value| since(owed).is_some_and(|from| all[from..].iter().any(bans));
        hide(&gone.name, by, !gone.owes.iter().all(said))?;
        change(home, |all| {
            for row in all.iter_mut().filter(|row| is(row, community) && belongs(row, Some(by))) {
                put_out(row);
                row["owes"] = Value::Null;
            }
            Ok(())
        })?;
    }
    Ok(gone)
}
pub(super) fn end_every(home: &Path, community: PublicKey) -> R<()> {
    change(home, |all| {
        for row in all.iter_mut().filter(|row| is(row, community)) {
            (row["ended"], row["out"]) = (json!(true), Value::Null);
        }
        Ok(())
    })
}
