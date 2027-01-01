//! Who was invited to the communities you started. It's never in the list of guests: an older Ferry turns away a list with
//! rows it doesn't know, and a member is never a guest.
use super::{is, key, word};
use crate::{R, answers::now, disk, way::Way};
use ferry_core::{Print, PublicKey, http::Caller};
use serde_json::{Value, json};
use std::{fs, path::Path};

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
pub(super) fn add(home: &Path, community: PublicKey, name: &str, way: Print) -> R<()> {
    change(home, |all| {
        let theirs = |row: &Value| is(row, community) && live(row) && word(row, "name") == name;
        if all.iter().any(|row| theirs(row) && row["by"].is_string()) {
            // They've joined, so this is a new way in for them. One they never used is no good any more.
            all.iter_mut().filter(|row| theirs(row) && row["by"].is_null()).for_each(|row| row["ended"] = json!(true));
        } else if all.iter().any(theirs) {
            return Err(format!("{name} has a link already. Remove them first, and then you can make another").into());
        }
        if all.iter().filter(|row| live(row)).count() >= MOST {
            return Err(format!("You've invited {MOST} people already. Remove somebody first").into());
        }
        // The oldest that ended are forgotten, so the list can't grow for ever.
        while all.len() >= 2 * MOST
            && let Some(old) = all.iter().position(|row| !live(row))
        {
            all.remove(old);
        }
        let community = community.to_string();
        all.push(json!({ "community": community, "name": name, "made": now(), "key": way.to_string(), "by": null }));
        Ok(())
    })
}
/// Ends somebody's invitation, and every other one they use, and says which writers they were. Somebody whose invitation
/// ended already is found again, so it can be done twice.
pub(super) fn end(home: &Path, community: PublicKey, name: &str) -> R<Vec<PublicKey>> {
    change(home, |all| {
        let called = |row: &&Value| is(row, community) && word(row, "name") == name;
        let any = all.iter().filter(called).any(live);
        let some: Vec<_> = all.iter().filter(called).filter(|row| live(row) == any).collect();
        if some.is_empty() {
            return Err(format!("Nobody called {name} is in this community").into());
        }
        let who: Vec<_> = some.iter().filter_map(|row| key(row, "by")).collect();
        for row in all.iter_mut().filter(|row| is(row, community)) {
            if word(row, "name") == name || key(row, "by").is_some_and(|by| who.contains(&by)) {
                row["ended"] = json!(true);
            }
        }
        Ok(who)
    })
}
/// Ends what somebody uses, hides what they said, and ends it again. Until they're banned, another link they hold lets
/// them back in.
pub(super) fn remove(
    home: &Path,
    community: PublicKey,
    name: &str,
    hide: impl Fn(PublicKey) -> R<()>,
) -> R<Vec<PublicKey>> {
    let mut who = end(home, community, name)?;
    who.iter().try_for_each(|by| hide(*by))?;
    for by in end(home, community, name)? {
        if !who.contains(&by) {
            hide(by)?;
            who.push(by);
        }
    }
    Ok(who)
}
pub(super) fn end_every(home: &Path, community: PublicKey) -> R<()> {
    change(home, |all| {
        all.iter_mut().filter(|row| is(row, community)).for_each(|row| row["ended"] = json!(true));
        Ok(())
    })
}
