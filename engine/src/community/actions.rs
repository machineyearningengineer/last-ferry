//! What a person can ask for. None of it is offered to an agent: each one gives somebody a way in, or is somebody's words.
use super::{MOST, call, change, find, host, key, members, mine, named, rows, swap, word};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::many,
    discussion::Folder,
    disk, invite,
    way::Way,
};
use ferry_core::{Print, http::Caller, name};
use serde_json::{Value, json};
use std::time::Duration;

/// How long somebody waits for a link to answer.
const LINK: Duration = Duration::from_secs(20);

const fn must(name: &'static str, says: &'static str) -> Need {
    Need { name, kind: Kind::Text, must: true, says }
}
const WHICH: Need = must("community", "Its key from communities, or its name if only one is called that");
pub(crate) const COMMUNITY: Action = Action {
    name: "community",
    says: "Start a community on this computer. Only people you invite can find it",
    needs: &[must("name", "What to call it"), may("about", Kind::Text, "The series it's about")],
    does: Does::Keys,
    run: community,
};
pub(crate) const COMMUNITIES: Action = Action {
    name: "communities",
    says: "The communities you started or joined, and whether anything you said is still waiting to be sent",
    needs: &[],
    does: Does::Keys,
    run: communities,
};
pub(crate) const INVITE: Action = Action {
    name: "community-invite",
    says: "Make a link that lets one person into a community you started",
    needs: &[
        WHICH,
        must("name", "Who it's for. Only you see this"),
        may("at", Kind::Text, "Where they'll reach you, like 100.64.0.7:7077. This computer's address, unless you say"),
    ],
    does: Does::Keys,
    run: invite,
};
const LINKED: Need = must("link", "The link they gave you");
pub(crate) const LOOK: Action = Action {
    name: "community-look",
    says: "See which community a link is for, without joining it",
    needs: &[LINKED],
    does: Does::Keys,
    run: look,
};
pub(crate) const JOIN: Action = Action {
    name: "community-join",
    says: "Join a community with the link somebody gave you. A link is for one person",
    needs: &[LINKED, must("name", "The name others see, up to 40 characters")],
    does: Does::Keys,
    run: join,
};
pub(crate) const MEMBERS: Action = Action {
    name: "community-members",
    says: "Who you've invited to a community, and whether they've joined",
    needs: &[WHICH],
    does: Does::Keys,
    run: list,
};
pub(crate) const REMOVE: Action = Action {
    name: "community-remove",
    says: "End one person's invitation at once and hide what they said",
    needs: &[WHICH, must("name", "The name you gave them")],
    does: Does::Keys,
    run: remove,
};
pub(crate) const LEAVE: Action = Action {
    name: "community-leave",
    says: "Leave a community you joined. What you've sent stays there",
    needs: &[WHICH],
    does: Does::Keys,
    run: leave,
};
pub(crate) const END: Action = Action {
    name: "community-end",
    says: "End a community you started and every invitation to it. Nothing that was said is deleted",
    needs: &[WHICH],
    does: Does::Keys,
    run: end,
};
pub(crate) const SYNC: Action = Action {
    name: "community-sync",
    says: "Send what you said and fetch what others said, now. It also happens by itself while Ferry is open",
    needs: &[may("community", Kind::Text, "Only this one")],
    does: Does::Keys,
    run: sync,
};

fn community(a: &Asked) -> R<Answer> {
    let clean = |of| a.text(of).map(name::clean).filter(|s| !s.is_empty());
    let (called, about) = (clean("name").ok_or("Give it a name")?, clean("about"));
    disk::make(a.home)?;
    let home = a.home.canonicalize()?;
    let community = change(&home, |all| {
        // Two with one name would look the same to you, so a second press never makes a second one.
        if all.iter().any(|row| row["mine"] == true && row["ended"] != true && word(row, "name") == called) {
            return Err(format!("You have a community called {called} already. Choose another name").into());
        }
        if all.len() >= MOST {
            return Err(format!("You're in {MOST} communities already. Leave one first").into());
        }
        let key = Folder::start(&home)?.to_string();
        all.push(json!({ "community": key, "name": called, "about": about, "mine": true }));
        Ok(key)
    })?;
    let text = format!(
        "{called} is ready. It's kept on this computer, and only people you invite can find it.\n  \
         ferry community-invite '{called}' NAME FOLDER\n\n{community}"
    );
    Ok(Answer::new(json!({ "community": community, "name": called, "about": about }), text))
}
fn state(row: &Value) -> &str {
    match word(row, "state") {
        _ if row["ended"] == true => "ended",
        _ if row["mine"] == true => "ok",
        "" => "never",
        state => state,
    }
}
fn communities(a: &Asked) -> R<Answer> {
    let (mut out, mut text) = (vec![], vec![]);
    for row in rows(a.home)? {
        let Some(community) = key(&row, "community") else { continue };
        let own = row["mine"] == true;
        let n = if own { host::joined(a.home, community)? as u64 } else { row["members"].as_u64().unwrap_or(0) };
        let waiting = Folder::managed(a.home, community)?.waiting()?;
        let how = match state(&row) {
            "ended" => "ended",
            "away" => "their Ferry is away",
            "never" => "not reached yet",
            _ if own => "yours",
            _ => "joined",
        };
        let left = if waiting > 0 { format!(", {waiting} waiting to be sent") } else { String::new() };
        text.push(format!("{} · {how} · {}{left}\n{community}", word(&row, "name"), many(n, "member")));
        out.push(json!({
            "community": row["community"], "name": row["name"], "about": row["about"], "mine": own, "members": n,
            "waiting": waiting, "reached": row["reached"], "state": state(&row),
        }));
    }
    if out.is_empty() {
        text.push("You aren't in a community yet. `ferry community NAME FOLDER` starts one".into());
    }
    Ok(Answer::new(json!({ "communities": out }), text.join("\n\n")))
}
fn invite(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let (community, row) = mine(a)?;
    let who = name::clean(a.text("name").unwrap_or(""));
    if who.is_empty() {
        return Err("Say who it's for".into());
    }
    let at = invite::reach(a)?;
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).map_err(|_| "couldn't make a link")?;
    let secret = Print::from_bytes(secret);
    members::add(a.home, community, &who, Way::from_link(Caller::Member, secret).key())?;
    let link = format!("{}{at}{}{secret}#{}", invite::SCHEME, call::ASKS, disk::key(a.home)?.public());
    let text = format!(
        "Send this to {who}, and to nobody else:\n  ferry community-join '{link}' NAME FOLDER\n\nThe first person to use \
         it joins {}, while you're sharing. They can't see your shelf. It isn't shown again.",
        word(&row, "name")
    );
    Ok(Answer::new(json!({ "name": who, "link": link }), text))
}
fn said(community: &str, called: &Value, about: &Value) -> Value {
    json!({ "community": community, "name": called, "about": about })
}
/// A link you've joined with already, so it can be pressed again.
fn known(a: &Asked, to: &crate::line::Place) -> R<Option<Value>> {
    let way = to.way.as_ref().map(|way| way.key().to_string());
    Ok(rows(a.home)?.into_iter().find(|row| row["key"].as_str() == way.as_deref() && key(row, "by") == Some(to.by)))
}
fn look(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let to = call::link(a.text("link").unwrap_or(""))?;
    let mut data = if let Some(row) = known(a, &to)? {
        said(word(&row, "community"), &row["name"], &row["about"])
    } else {
        let about = call::Call::open(&to, LINK)?.about()?;
        said(&about.community.to_string(), &json!(about.name), &json!(about.about))
    };
    data["host"] = json!(to.host);
    let text = format!("This link lets you join {}", word(&data, "name"));
    Ok(Answer::new(data, text))
}
fn join(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let called = name::clean(a.text("name").unwrap_or(""));
    if called.is_empty() || called.chars().count() > 40 {
        return Err("Choose a name up to 40 characters".into());
    }
    let to = call::link(a.text("link").unwrap_or(""))?;
    disk::make(a.home)?;
    let home = a.home.canonicalize()?;
    let mut line = call::Call::open(&to, LINK)?;
    let before = known(a, &to)?;
    // Once it's been used, the community's name is only for the writer who used it.
    let community = match before.as_ref().and_then(|row| key(row, "community")) {
        Some(community) => community,
        None => line.about()?.community,
    };
    if find(&home, community).is_ok_and(|row| row["mine"] == true) {
        return Err("You started this community, so you're in it already".into());
    }
    line.sit(&Folder::writer(&home, community)?)?;
    let about = line.about()?;
    let way = to.way.as_ref().map(|way| way.key().to_string());
    swap::joined(
        &home,
        json!({
            "community": community.to_string(), "name": about.name, "about": about.about, "mine": false, "as": called,
            "host": to.host, "by": to.by.to_string(), "key": way,
        }),
    )?;
    drop(line);
    swap::all(&home, vec![community]);
    let text = format!("You've joined {}. Others see you as {called}", about.name);
    Ok(Answer::new(said(&community.to_string(), &json!(about.name), &json!(about.about)), text))
}
fn list(a: &Asked) -> R<Answer> {
    let (community, row) = mine(a)?;
    let all = members::of(a.home, community)?;
    let one = |row: &Value| json!({ "name": row["name"], "joined": row["by"].is_string(), "made": row["made"], "by": row["by"] });
    let line = |row: &Value| {
        format!("{}, {}", word(row, "name"), if row["by"].is_string() { "joined" } else { "hasn't used the link yet" })
    };
    let mut text: Vec<String> = all.iter().map(line).collect();
    if all.is_empty() {
        text.push(format!("Nobody is invited to {} yet", word(&row, "name")));
    }
    Ok(Answer::new(json!({ "members": all.iter().map(one).collect::<Vec<_>>() }), text.join("\n")))
}
fn remove(a: &Asked) -> R<Answer> {
    let (community, _) = mine(a)?;
    let who = name::clean(a.text("name").unwrap_or(""));
    // The way in goes first, so nothing more arrives while the rest is written down.
    let writers = members::end(a.home, community, &who)?;
    let talk = Folder::managed(a.home, community)?;
    for by in &writers {
        talk.ban(*by).map_err(|e| format!("{who} can't come in any more, but what they said isn't hidden yet: {e}"))?;
    }
    let data = json!({ "removed": who, "by": writers.first().map(ToString::to_string) });
    Ok(Answer::new(data, format!("{who} can't come in any more, and what they said is hidden")))
}
fn leave(a: &Asked) -> R<Answer> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    let called = word(&row, "name");
    if row["mine"] == true {
        return Err("You started this community. End it instead, and nobody can come in any more".into());
    }
    change(a.home, |all| {
        all.retain(|row| !super::is(row, community));
        Ok(())
    })?;
    let text = format!("You've left {called}. What you've sent stays there. Anything still waiting won't be sent");
    Ok(Answer::new(json!({ "left": called }), text))
}
fn end(a: &Asked) -> R<Answer> {
    let (community, row) = mine(a)?;
    super::set(a.home, community, |row| row["ended"] = json!(true))?;
    members::end_every(a.home, community)?;
    let called = word(&row, "name");
    let text = format!("{called} has ended, and so has every invitation. Nothing that was said is deleted");
    Ok(Answer::new(json!({ "ended": called }), text))
}
fn sync(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let some = match a.text("community") {
        Some(_) => {
            let one = named(a, "community")?;
            find(a.home, one)?;
            vec![one]
        }
        None => swap::theirs(a.home, true)?,
    };
    let (mut out, mut text) = (vec![], vec![]);
    for (community, went) in swap::all(a.home, some) {
        let Ok(row) = find(a.home, community) else { continue };
        let how = match state(&row) {
            "ok" => format!("{} sent, {} new", went.sent, went.got),
            "ended" => "this has ended".into(),
            _ => "their Ferry is away. What you said is sent once it's back".into(),
        };
        text.push(format!("{}: {how}", word(&row, "name")));
        out.push(json!({
            "community": community.to_string(), "state": state(&row), "sent": went.sent, "got": went.got,
        }));
    }
    if out.is_empty() {
        text.push("There's nobody to swap with. Communities you started are kept here".into());
    }
    Ok(Answer::new(json!({ "synced": out }), text.join("\n")))
}
