//! What a person can ask for. None of it is offered to an agent: each one gives somebody a way in, or is somebody's words.
use super::{
    MOST, SHORT, call, change, every, find, here, host, key, members, mine, named, rows, short, swap, typed, word,
};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::many,
    discussion::Folder,
    disk, invite,
    way::Way,
};
use ferry_core::{Print, http::Caller};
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
    needs: &[
        must("name", "What to call it"),
        may("about", Kind::Text, "The series it's about"),
        may("as", Kind::Text, "The name others see beside what you say. What it's called, unless you say"),
    ],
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
        must("name", "Who it's for. Only you see this. For another link that only one member can use, their id"),
        may("at", Kind::Text, "Where they'll reach you, like 100.64.0.7:7077. This computer's address, unless you say"),
        may("again", Kind::Yes, "End a link that nobody has used, and make another. Whoever has joined stays"),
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
    needs: &[WHICH, must("name", "The name you gave them, or their id from community-members")],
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
    let (called, about, who) = (typed(a, "name")?.ok_or("Give it a name")?, typed(a, "about")?, short(a, "as")?);
    disk::make(a.home)?;
    let home = a.home.canonicalize()?;
    let (community, speaks) = change(&home, |all| {
        // Two with one name would look the same to you, so a second press never makes a second one.
        if all.iter().any(|row| row["mine"] == true && row["ended"] != true && super::same(row, &called)) {
            return Err(format!("You have a community called {called} already. Choose another name").into());
        }
        if all.iter().filter(|row| here(row)).count() >= MOST {
            return Err(format!("You're in {MOST} communities already. Leave one first").into());
        }
        let key = Folder::start(&home)?.to_string();
        let row = json!({ "community": key, "name": called, "about": about, "mine": true, "as": who });
        let speaks = super::speaks(&row);
        all.push(row);
        Ok((key, speaks))
    })?;
    let text = format!(
        "{called} is ready. It's kept on this computer, and only people you invite can find it. Others see \
         you as {speaks}.\n  \
         ferry community-invite '{called}' NAME FOLDER\n\n{community}"
    );
    Ok(Answer::new(json!({ "community": community, "name": called, "about": about, "as": speaks }), text))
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
        let (waiting, refused) = Folder::managed(a.home, community)?.waiting()?;
        let how = match state(&row) {
            "ended" => "ended",
            "away" => "their Ferry is away",
            "never" => "not reached yet",
            "partly" => "joined, and not everything is here yet",
            _ if own => "yours",
            _ => "joined",
        };
        let mut left = if waiting > 0 { format!(", {waiting} waiting to be sent") } else { String::new() };
        if refused > 0 {
            left.push_str(&format!(", {refused} not kept by their Ferry. `comments` says why"));
        }
        text.push(format!("{} · {how} · {}{left}\n{community}", word(&row, "name"), many(n, "member")));
        out.push(json!({
            "community": row["community"], "name": row["name"], "about": row["about"],
            "as": super::speaks(&row), "mine": own, "members": n, "waiting": waiting, "refused": refused,
            "reached": row["reached"], "state": state(&row),
        }));
    }
    if out.is_empty() {
        text.push("You aren't in a community yet".into());
    }
    Ok(Answer::new(json!({ "communities": out }), text.join("\n\n")))
}
fn invite(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let (community, row) = mine(a)?;
    let who = typed(a, "name")?.ok_or("Say who it's for")?;
    let at = invite::reach(a)?;
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).map_err(|_| "couldn't make a link")?;
    let secret = Print::from_bytes(secret);
    let way = Way::from_link(Caller::Member, secret).key();
    let (who, id) = members::add(a.home, community, &who, way, a.yes("again"))?;
    let link = format!("{}{at}{}{secret}#{}", invite::SCHEME, call::ASKS, disk::key(a.home)?.public());
    let text = format!(
        "Send this to {who}, and to nobody else:\n  ferry community-join '{link}' NAME FOLDER\n\nThe first person to use \
         it joins {}, while you're sharing. They can't see your shelf. It isn't shown again.",
        word(&row, "name")
    );
    Ok(Answer::new(json!({ "name": who, "id": id, "link": link }), text))
}
fn said(community: &str, called: &Value, about: &Value) -> Value {
    json!({ "community": community, "name": called, "about": about })
}
/// A link you've joined with already, so it can be pressed again.
fn known(a: &Asked, to: &crate::line::Place) -> R<Option<Value>> {
    let way = to.way.as_ref().map(|way| way.key().to_string());
    Ok(every(a.home)?.into_iter().find(|row| row["key"].as_str() == way.as_deref() && key(row, "by") == Some(to.by)))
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
    let who = short(a, "name")?.ok_or(SHORT)?;
    let to = call::link(a.text("link").unwrap_or(""))?;
    disk::make(a.home)?;
    let home = a.home.canonicalize()?;
    let mut line = call::Call::open(&to, LINK)?;
    let before = known(a, &to)?;
    // Once it's been used, they only tell the writer who used it what it's for.
    let (community, called) = match &before {
        Some(row) => (key(row, "community").ok_or("The list of your communities is damaged")?, row["name"].clone()),
        None => line.about().map(|about| (about.community, json!(about.name)))?,
    };
    if find(&home, community).is_ok_and(|row| row["mine"] == true) {
        return Err("You started this community, so you're in it already".into());
    }
    // Written down before the link is used up. If we stop anywhere after that, it's still our link, and it carries on.
    let row = json!({
        "community": community.to_string(), "name": called, "mine": false, "as": who, "host": to.host,
        "by": to.by.to_string(), "key": to.way.as_ref().map(|way| way.key().to_string()),
    });
    let writer = Folder::writer(&home, community)?;
    let was = swap::put(&home, community, Some(row))?;
    if let Err(e) = line.sit(&writer) {
        // A link that doesn't work never costs you the one that does.
        if e.is::<call::No>() {
            swap::put(&home, community, was)?;
        }
        return Err(e);
    }
    drop(line);
    swap::all(&home, vec![community]);
    let row = find(&home, community)?;
    let text = format!("You've joined {}. Others see you as {who}", word(&row, "name"));
    Ok(Answer::new(said(word(&row, "community"), &row["name"], &row["about"]), text))
}
fn list(a: &Asked) -> R<Answer> {
    let (community, row) = mine(a)?;
    let all = members::of(a.home, community)?;
    let mut rows: Vec<(&Value, Vec<&str>)> = vec![];
    for row in &all {
        // Another link for the same member is still one member.
        match rows.iter_mut().find(|(one, _)| members::id(one) == members::id(row)) {
            Some((one, also)) => also.extend(Some(word(row, "name")).filter(|name| !super::same(one, name))),
            None => rows.push((row, vec![])),
        }
    }
    let (mut out, mut text) = (vec![], vec![]);
    for (row, also) in &rows {
        let (id, name, used) = (members::id(row), word(row, "name"), row["by"].is_string());
        let twice = used && members::writers(all.iter().filter(|row| super::same(row, name))).len() > 1;
        let clash = rows.iter().filter(|(row, _)| super::same(row, name)).count() > 1;
        let how = if used { "joined" } else { "hasn't used the link yet" };
        text.push(format!(
            "{name}, {how}{}",
            if clash { format!(". Another one has this name too\n  {id}") } else { String::new() }
        ));
        out.push(json!({
            "name": name, "joined": used, "made": row["made"], "by": row["by"], "id": id, "since": row["since"],
            "twice": twice, "also": also, "for": row["for"],
        }));
    }
    if out.is_empty() {
        text.push(format!("Nobody is invited to {} yet", word(&row, "name")));
    }
    Ok(Answer::new(json!({ "members": out }), text.join("\n")))
}
fn remove(a: &Asked) -> R<Answer> {
    let (community, _) = mine(a)?;
    let talk = Folder::managed(a.home, community)?;
    // The way in goes first, so nothing more arrives while the rest is written down.
    let gone = members::remove(
        a.home,
        community,
        &super::called(a.text("name").unwrap_or("")).unwrap_or_default(),
        |who, by| {
            let but = |e| format!("{who} can't come in any more, but what they said isn't hidden yet: {e}");
            Ok(talk.ban(by).map_err(but)?)
        },
    )?;
    let mut text = format!("{} can't come in any more, and what they said is hidden", gone.name);
    if gone.unused > 0 {
        text.push_str(". Another link with that name hasn't been used, and it still works");
    }
    let data = json!({ "removed": gone.name, "by": gone.by.map(|by| by.to_string()), "unused": gone.unused });
    Ok(Answer::new(data, text))
}
fn leave(a: &Asked) -> R<Answer> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    let called = word(&row, "name");
    if row["mine"] == true {
        return Err("You started this community. End it instead, and nobody can come in any more".into());
    }
    super::set(a.home, community, |row| row["left"] = json!(true))?;
    let text = format!(
        "You've left {called}. What you've sent stays there. Anything still waiting is only sent if you come back"
    );
    Ok(Answer::new(json!({ "left": called }), text))
}
fn end(a: &Asked) -> R<Answer> {
    let (community, row) = mine(a)?;
    // The invitations first, so this can be done again if it stops halfway.
    members::end_every(a.home, community)?;
    super::set(a.home, community, |row| row["ended"] = json!(true))?;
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
        // What's written down may be from last time.
        let (state, went) = went.map_or(("away", Default::default()), |went| (state(&row), went));
        let how = match state {
            "ok" => format!("{} sent, {} new", went.sent, went.got),
            "partly" => format!("{} sent, {} new, and the rest comes next time", went.sent, went.got),
            "ended" => "this has ended".into(),
            _ => "their Ferry is away. What you said is sent once it's back".into(),
        };
        let (_, refused) = Folder::managed(a.home, community)?.waiting()?;
        let not = if refused > 0 { format!(", {refused} not kept. `comments` says why") } else { String::new() };
        text.push(format!("{}: {how}{not}", word(&row, "name")));
        out.push(json!({
            "community": community.to_string(), "state": state, "sent": went.sent, "got": went.got,
            "refused": refused,
        }));
    }
    if out.is_empty() {
        text.push("There's nobody to swap with. Communities you started are kept here".into());
    }
    Ok(Answer::new(json!({ "synced": out }), text.join("\n")))
}
