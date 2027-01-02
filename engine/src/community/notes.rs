//! Reports and appeals. They go only to whoever keeps the community, and they're never in the list of what's said there, so
//! nobody can ask for one. The host keeps what came, and a member keeps what they sent, both in the same kind of file.
use super::{call::Call, dir, host, key, word};
use crate::{
    R,
    answers::now,
    discussion::{Folder, Refused},
    disk,
};
use ferry_core::{Print, PublicKey, http::Thing, list};
use ferry_discussion::{Decision, Note};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const FILE: &str = "notes.json";
/// How many reports of one person can wait for the host, so nobody buries the rest.
const OPEN: usize = 20;
/// How many reports there can be. The oldest that don't wait for the host make room for new ones.
const MOST: usize = 5000;
/// How many are sent in one go, before anything else.
const ONCE: usize = 50;

pub(super) fn rows(home: &Path, community: PublicKey) -> R<Vec<Value>> {
    disk::saved(&dir(home, community).join(FILE), "list of reports", |row| {
        ["id", "of"].iter().all(|need| print(row, need).is_some()) && row["action"].is_string()
    })
}
pub(super) fn change<T>(home: &Path, community: PublicKey, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    let at = dir(home, community);
    disk::make(&at)?;
    let _turn = disk::turn(&at, FILE)?;
    let mut all = rows(home, community)?;
    let done = how(&mut all)?;
    disk::secret(&at.join(FILE), &serde_json::to_vec(&all)?)?;
    Ok(done)
}
pub(super) fn print(row: &Value, of: &str) -> Option<Print> {
    Print::read(row[of].as_str()?)
}
pub(super) fn open(row: &Value) -> bool {
    row["closed"] != true
}
/// Whether this decision is against somebody. It may have ended since.
pub(super) fn against(d: &Decision, by: PublicKey) -> bool {
    match d.action.as_str() {
        "ban" => d.target.as_deref().and_then(PublicKey::read) == Some(by),
        "hide" => d.author == Some(by),
        _ => false,
    }
}
/// The decisions that somebody took back.
pub(super) fn undone(all: &[(Print, Decision)]) -> BTreeSet<Print> {
    let undo = all.iter().filter(|(_, d)| d.action == "undo");
    undo.filter_map(|(_, d)| Print::read(d.target.as_deref()?)).collect()
}

/// Keeps a report or an appeal. Everything in it is somebody else's word. Somebody whose way in ended can only appeal.
pub(super) fn hear(home: &Path, community: PublicKey, by: PublicKey, id: Print, raw: &[u8], member: bool) -> R<()> {
    let note = list::open_claimed::<Note>(raw).map_err(|_| Refused("wrong"))?;
    if note.by != by || note.to != community || Print::of(&serde_json::to_vec(&note)?) != id {
        return Err(Refused("wrong").into());
    }
    // The same one again changes nothing, so nothing is written.
    if rows(home, community)?.iter().any(|row| print(row, "id") == Some(id)) {
        return Ok(());
    }
    let talk = Folder::managed(home, community)?;
    let _turn = talk.turn()?;
    let (all, policy) = talk.record()?;
    let report = note.action == "report";
    let kept = if !report {
        if !policy.stands(note.of) || !all.iter().any(|(id, d)| *id == note.of && against(d, by)) {
            return Err(Refused("gone").into());
        }
        None
    } else if !member || policy.banned(by) {
        return Err(Refused("removed").into());
    } else {
        Some(talk.kept_by(policy)?)
    };
    let (here, back) = kept.as_ref().map(|kept| (kept.open(), kept.taken_back())).unwrap_or_default();
    let aside = kept.as_ref().is_some_and(|kept| kept.has(note.of) && kept.at(note.of).is_none());
    change(home, community, |rows| {
        if rows.iter().any(|row| print(row, "id") == Some(id)) {
            return Ok(());
        }
        if aside {
            return Err(Refused("aside").into());
        }
        if report && here.get(&note.of).is_none_or(|writer| *writer == by) {
            return Err(Refused("gone").into());
        }
        let about = |row: &&Value| row["action"] == *note.action && print(row, "of") == Some(note.of);
        if rows.iter().filter(about).any(|row| key(row, "by") == Some(by)) {
            return Err(Refused("twice").into());
        }
        // Once the host looked at a comment and left it, more reports about it don't ask again.
        let closed = rows.iter().filter(about).any(|row| row["all"] == true);
        if report {
            let reports = |row: &&Value| row["action"] == "report";
            let waits =
                |row: &&Value| reports(row) && open(row) && print(row, "of").is_some_and(|of| here.contains_key(&of));
            if !closed && rows.iter().filter(waits).filter(|row| key(row, "by") == Some(by)).count() >= OPEN {
                return Err(Refused("many").into());
            }
            if rows.iter().filter(reports).count() >= MOST {
                // What's gone for good first. That the host looked at a comment and left it is remembered longest.
                let gone = |of: Print| back.contains(&of) || !kept.as_ref().is_some_and(|kept| kept.has(of));
                let last = |row: &Value| (!print(row, "of").is_some_and(gone), row["all"] == true);
                let old = rows.iter().enumerate().filter(|(_, row)| reports(row) && !waits(row));
                let (old, _) = old.min_by_key(|(_, row)| last(row)).ok_or(Refused("many"))?;
                rows.remove(old);
            }
        }
        rows.push(json!({
            "id": id, "action": note.action, "of": note.of, "by": by.to_string(), "say": note.say, "when": now(),
            "closed": closed,
        }));
        Ok(())
    })
}
/// What the host dismissed of what somebody sent, so their Ferry can say so. A list that can't be read says nothing, and
/// everything else goes on. The host hears about it in their own reports.
pub(super) fn settled(home: &Path, community: PublicKey, by: PublicKey, appeals: bool) -> Vec<Print> {
    let all = rows(home, community).unwrap_or_default();
    let theirs = all.iter().filter(|row| key(row, "by") == Some(by) && !open(row));
    theirs.filter(|row| !appeals || row["action"] == "appeal").filter_map(|row| print(row, "id")).collect()
}

/// Writes down something for the host. It's sent at the next sync. One of each is enough, unless the last one
/// missed what it was about. A comment that was hidden just then can be back by now.
pub(super) fn queue(home: &Path, talk: &Folder, action: &str, of: Print, say: &str) -> R<Print> {
    let lost = |row: &Value| row["no"].as_str().is_some_and(|no| no != "twice" && !Refused::read(no).passes());
    change(home, talk.community(), |rows| {
        rows.retain(|row| row["action"] != action || print(row, "of") != Some(of) || !lost(row));
        if rows.iter().any(|row| row["action"] == action && print(row, "of") == Some(of)) {
            return Err(if action == "report" {
                "You've reported that already"
            } else {
                "You've appealed that already. You can do it once"
            }
            .into());
        }
        let (id, raw) = talk.ask(action, of, say)?;
        rows.push(json!({
            "id": id, "action": action, "of": of, "say": say, "when": now(), "raw": String::from_utf8(raw)?,
            "sent": false, "closed": false,
        }));
        Ok(id)
    })
}
/// Sends what the host hasn't heard, and learns what they dismissed.
pub(super) fn send(home: &Path, talk: &Folder, call: &mut Call, said: &Value, appeals: bool) -> R<()> {
    let community = talk.community();
    let all = rows(home, community)?;
    let ids = said["settled"].as_array().into_iter().flatten();
    let settled: BTreeSet<_> = ids.filter_map(|id| Print::read(id.as_str()?)).collect();
    let done = |row: &Value| open(row) && print(row, "id").is_some_and(|id| settled.contains(&id));
    if all.iter().any(done) {
        change(home, community, |rows| {
            rows.iter_mut().filter(|row| done(row)).for_each(|row| row["closed"] = json!(true));
            Ok(())
        })?;
    }
    let due = |row: &&Value| {
        let no = row["no"].as_str().map(Refused::read);
        row["sent"] != true
            && (!appeals || row["action"] == "appeal")
            && no.is_none_or(|no| no.again(false, row["tried"].as_u64()))
    };
    for row in all.iter().filter(due).take(ONCE) {
        let Some(id) = print(row, "id") else { continue };
        let sent = [b"{}\n", word(row, "raw").as_bytes()].concat();
        let answer = call.give(Thing::Talk(Some(id)), &sent)?;
        let no = (answer["kept"] != true).then(|| Refused::read(answer["no"].as_str().unwrap_or("")).0);
        change(home, community, |rows| {
            for row in rows.iter_mut().filter(|row| print(row, "id") == Some(id)) {
                (row["sent"], row["no"], row["tried"]) = (json!(no.is_none()), json!(no), json!(now()));
            }
            Ok(())
        })?;
    }
    Ok(())
}
/// What somebody who was removed hears: which decision it was, when and why. Nothing else is said to them.
pub(super) fn removed(home: &Path, community: PublicKey, by: PublicKey) -> R<Value> {
    if host::over(home, community)? {
        return Ok(Value::Null);
    }
    let talk = Folder::managed(home, community)?;
    let (all, policy) = talk.record()?;
    let ban = all.iter().rev().find(|(id, d)| d.action == "ban" && against(d, by) && policy.stands(*id));
    Ok(ban.map_or(Value::Null, |(id, d)| {
        let mut said = talk.reasons(*id, d);
        said["decision"] = json!(id);
        said
    }))
}
