//! Who may come in. A shelf starts with nobody: only your own devices, and people you gave a link to. Each link is for one
//! person and can be ended by itself. A shelf can be public instead, and then anybody may ask.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{many, now},
    community, devices, disk, ours,
    share::Site,
    shelf::Shelf,
    way::Way,
};
use ferry_core::{
    Print, PublicKey,
    http::{self, Caller, Request, Thing},
    name,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, num::NonZeroU16, path::Path};

/// Everybody who was invited, to any shelf. It's never swapped with your devices, and it's never in the comics folder.
const FILE: &str = "guests.json";
/// What an invitation starts with, so a phone opens the app. It never starts with http, because a browser would send the
/// secret where anybody on the network can read it.
pub(crate) const SCHEME: &str = "ferry://";
/// Enough for anybody. Each one is tried whenever somebody comes in.
const MOST: usize = 500;

fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of who you've invited", |row| {
        row["name"].is_string()
            && row["shelf"].is_string()
            && row.get("limited").or_else(|| row.get("key")).and_then(Value::as_str).and_then(Print::read).is_some()
    })
}
/// Changes the list, one program at a time, so ending one invitation can't be undone by making another.
fn change<T>(home: &Path, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    let _turn = disk::turn(home, FILE)?;
    let mut all = rows(home)?;
    let done = how(&mut all)?;
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    Ok(done)
}
fn called(row: &Value) -> &str {
    row["name"].as_str().unwrap_or("")
}
/// Hold the same lock as invite and uninvite until a reviewed change commits.
/// Take it before the shelf transaction, as uninvite also writes to the shelf.
pub(crate) fn audience(shelf: &Shelf, home: &Path) -> R<(fs::File, Print)> {
    let guard = disk::turn(home, FILE)?;
    Ok((guard, Print::of(&serde_json::to_vec(&mine(shelf, home)?)?)))
}
/// The ones for this shelf.
fn mine(shelf: &Shelf, home: &Path) -> R<Vec<Value>> {
    Ok(rows(home)?.into_iter().filter(|row| row["shelf"] == shelf.folder()).collect())
}
/// Ends all of them, for every shelf and every community, and says whether there were any. It works even if a list can't
/// be read, and trouble with one never keeps the other.
pub(crate) fn end_all(home: &Path) -> R<bool> {
    let (guests, members) = (end_guests(home), community::end_all(home));
    Ok(guests? | members?)
}
fn end_guests(home: &Path) -> R<bool> {
    let _turn = disk::turn(home, FILE)?;
    let at = home.join(FILE);
    match rows(home) {
        Ok(all) if all.is_empty() => Ok(false),
        Ok(_) => disk::secret(&at, b"[]").map(|()| true),
        // After theft all invitations must stop working, even a damaged list.
        Err(e) => {
            if !fs::symlink_metadata(&at)?.is_file() {
                return Err(e);
            }
            fs::rename(&at, disk::free_name(home, "guests-damaged.json"))?;
            Ok(true)
        }
    }
}

/// Everything that lets somebody in just now. If one of them can't be read, the others still work.
fn ways(shelf: &Shelf, home: &Path) -> Vec<Way> {
    let guest = |row: &Value| {
        // Older programs only know "key". They must ignore limited invitations.
        let limited = row.get("limited").is_some();
        let key = Print::read(row[if limited { "limited" } else { "key" }].as_str()?)?;
        let mut way = Way::new(Caller::Guest, key);
        way.scope = limited.then(|| Print::of(key.as_bytes()));
        Some(way)
    };
    let guests = mine(shelf, home).map(|all| all.iter().filter_map(guest).collect());
    let devices = [ours::way(home), devices::waiting(shelf, home)].map(|way| way.map(|way| way.into_iter().collect()));
    let read = |some: R<Vec<Way>>| some.inspect_err(|e| eprintln!("ferry: {e}")).unwrap_or_default();
    devices.into_iter().chain([guests, community::ways(home)]).flat_map(read).collect()
}
/// What somebody proved they have, if it lets them in.
fn proved(shelf: &Shelf, home: &Path, me: PublicKey, line: Print, proof: Print) -> Option<Way> {
    ways(shelf, home).into_iter().find(|way| way.proved(me, line, proof))
}
/// Who somebody is, from what they proved when they came in. It's worked out again for each question, so an invitation that
/// ends stops working on a line that's already open, and is forgotten.
/// Anybody may come in at a public shelf's `ferry share`, which somebody started to share it. An app's door opens for your
/// devices and guests, on whatever network you're on, so there everybody has to prove it.
fn caller(shelf: &Shelf, home: &Path, way: &mut Option<Way>, app: bool) -> R<Caller> {
    if way.is_some() {
        let all = ways(shelf, home);
        way.take_if(|way| !all.contains(way));
    }
    if let Some(way) = way {
        return Ok(way.caller);
    }
    Ok(if !app && is_public(shelf)? { Caller::Guest } else { Caller::Stranger })
}
/// Who's asking, after everything they've proved on this line. If we can't tell, they're a stranger.
pub(crate) fn asking(site: &Site, line: Option<Print>, asked: Option<&Request>, way: &mut Option<Way>) -> Caller {
    let found = site.with(|shelf| {
        if let Some(line) = line
            && let Some(Request { thing: Some(Thing::Line(Some(proof))), gives: None, .. }) = asked
            && let Some(new) = proved(shelf, &site.home, site.key.public(), line, *proof)
        {
            *way = Some(new);
        }
        caller(shelf, &site.home, way, site.pass.out.is_some())
    });
    found.inspect_err(|e| eprintln!("ferry: {e}")).unwrap_or(Caller::Stranger)
}
/// Whether anybody has an invitation to this shelf that still works.
pub(crate) fn any(shelf: &Shelf, home: &Path) -> R<bool> {
    Ok(!mine(shelf, home)?.is_empty())
}
pub(crate) fn is_public(shelf: &Shelf) -> R<bool> {
    Ok(shelf.own("public")?.is_some_and(|yes| yes == "1"))
}

const NAME: Need = Need { name: "name", kind: Kind::Text, must: true, says: "Who it's for. Only you see this" };
pub(crate) const INVITE: Action = Action {
    name: "invite",
    says: "Invite someone to copy this shelf or just one pile, until you end the link",
    needs: &[
        NAME,
        may("pile", Kind::Text, "Only the chapters in this pile now, by its id from piles"),
        may("at", Kind::Text, "Where they'll reach you, like 100.64.0.7:7077. This computer's address, unless you say"),
    ],
    does: Does::Keys,
    run: invite,
};
pub(crate) const GUESTS: Action = Action {
    name: "guests",
    says: "Who you've invited to this shelf, and whether it's public",
    needs: &[],
    does: Does::LooksFurther,
    run: guests,
};
pub(crate) const UNINVITE: Action = Action {
    name: "uninvite",
    says: "End one person's link. It stops working at once. What they've copied is theirs",
    needs: &[Need { says: "The name you gave it", ..NAME }],
    does: Does::Changes,
    run: uninvite,
};
pub(crate) const PUBLIC: Action = Action {
    name: "public",
    says: "Let anybody in without an invitation. Your address, the shelf's name and every title are visible to whoever can reach this computer",
    needs: &[may("off", Kind::Yes, "Only people you invited, and your own devices")],
    does: Does::Keys,
    run: public,
};

pub(crate) fn has_port(at: &str) -> bool {
    at.rsplit_once(':').is_some_and(|(_, port)| port.parse::<NonZeroU16>().is_ok())
}
/// Where somebody you invite will reach this computer.
pub(crate) fn reach(a: &Asked) -> R<String> {
    Ok(match a.text("at") {
        Some(at) if has_port(at) && http::welcome(at, false) => at.to_string(),
        Some(_) => return Err("`at` is an address and a port, like 100.64.0.7:7077".into()),
        None => {
            let door = devices::door(&a.shelf()?)?.ok_or(
                "They have to be able to reach this computer. Leave `ferry share --network FOLDER` running, then try again",
            )?;
            door.trim_start_matches("http://").split('/').next().unwrap_or_default().to_string()
        }
    })
}
fn invite(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let (shelf, who) = (a.shelf()?, name::clean(a.text("name").unwrap_or("")));
    let at = reach(a)?;
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).map_err(|_| "couldn't make a link")?;
    let secret = Print::from_bytes(secret);
    let key = Way::from_link(Caller::Guest, secret).key().to_string();
    let pile = a.text("pile").map(|_| crate::pile::one(a, &shelf, "pile")).transpose()?;
    let limited = pile.is_some();
    let chapters = change(a.home, |all| {
        let here = |row: &&Value| row["shelf"] == shelf.folder();
        if all.iter().filter(here).any(|row| called(row) == who) {
            return Err(format!(
                "{who} has a link already. `ferry uninvite '{who}' FOLDER` ends it, and then you can make another"
            )
            .into());
        }
        if all.iter().filter(here).count() >= MOST {
            return Err(format!("You've invited {MOST} people already. End one first").into());
        }
        let mut row = json!({ "shelf":shelf.folder(), "name":who, "made":now() });
        let chapters = if let Some(pile) = pile {
            if is_public(&shelf)? {
                return Err("Stop public sharing before inviting someone to just a pile".into());
            }
            let scope = Print::of(Way::from_link(Caller::Guest, secret).key().as_bytes());
            let count = shelf.select_for(scope, &pile, &disk::key(a.home)?)?;
            crate::sign::refresh(&shelf, a.home)?;
            row["limited"] = json!(key);
            Some(count)
        } else {
            row["key"] = json!(key);
            None
        };
        all.push(row);
        Ok(chapters)
    })?;
    let link = format!("{SCHEME}{at}/?invite={secret}#{}", disk::key(a.home)?.public());
    let what = if limited { "only the chapters in this pile today" } else { "this shelf" };
    let text = format!(
        "Send this to {who}, and to nobody else:\n  ferry copy '{link}' FOLDER\n\nWhoever has it can see {what} and \
         copy it, while you're sharing. `ferry uninvite '{who}' FOLDER` ends it. It isn't shown again."
    );
    Ok(Answer::new(json!({ "name": who, "link": link, "chapters":chapters }), text))
}
fn guests(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let (all, open) = (mine(&shelf, a.home)?, is_public(&shelf)?);
    let since = |row: &Value| match now().saturating_sub(row["made"].as_u64().unwrap_or(0)) / 86_400 {
        0 => "today".into(),
        days => format!("{} ago", many(days, "day")),
    };
    let mut text: Vec<String> = all
        .iter()
        .map(|row| {
            let scope = if row.get("limited").is_some() { " (one pile)" } else { "" };
            format!("{}{scope}, invited {}", called(row), since(row))
        })
        .collect();
    if all.is_empty() {
        text.push("Nobody is invited. `ferry invite NAME FOLDER` makes a link for one person".into());
    }
    if open {
        text.push(
            "This shelf is public, so anybody else can come in too. `ferry public --off FOLDER` stops that".into(),
        );
    }
    let rows: Vec<Value> = all
        .iter()
        .map(|row| json!({ "name": row["name"], "made": row["made"], "limited":row.get("limited").is_some() }))
        .collect();
    Ok(Answer::new(json!({ "guests": rows, "public": open }), text.join("\n")))
}
/// The invitation that `uninvite` would end.
pub(crate) fn stands(shelf: &Shelf, home: &Path, who: &str) -> R<BTreeSet<String>> {
    let who = name::clean(who);
    Ok(mine(shelf, home)?.iter().filter(|row| called(row) == who).map(Value::to_string).collect())
}
fn uninvite(a: &Asked) -> R<Answer> {
    let (shelf, who) = (a.shelf()?, name::clean(a.text("name").unwrap_or("")));
    let ended = change(a.home, |all| {
        for row in all.iter().filter(|r| r["shelf"] == shelf.folder() && called(r) == who) {
            if let Some(key) = row["limited"].as_str().and_then(Print::read) {
                shelf.end_selection(Print::of(key.as_bytes()))?;
            }
        }
        let before = all.len();
        all.retain(|row| row["shelf"] != shelf.folder() || called(row) != who);
        Ok(before - all.len())
    })?;
    if ended == 0 {
        return Err(format!("Nobody called {who} is invited. `ferry guests FOLDER` lists them").into());
    }
    let mut text = format!("{who}'s link has stopped working. What they've copied is theirs");
    if is_public(&shelf)? {
        text += ". This shelf is public, so they can still come in like anybody else. `ferry public --off FOLDER` stops that";
    }
    Ok(Answer::new(json!({ "ended": who }), text))
}
fn public(a: &Asked) -> R<Answer> {
    if !a.yes("off") {
        disk::sharing(a.home)?;
    }
    let (shelf, open) = (a.shelf()?, !a.yes("off"));
    shelf.set("public", if open { "1" } else { "0" })?;
    let link = devices::door(&shelf)?.filter(|_| open);
    let text = if !open {
        "Only your own devices and people you invited can come in now".into()
    } else {
        let link = link.as_ref().map_or_else(
            || "It starts once `ferry share --network FOLDER` is running.".into(),
            |link| format!("This link is for anybody:\n  ferry copy '{link}' FOLDER"),
        );
        format!(
            "Public. Whoever can reach this computer sees its address, what this shelf is called and every title on it, and \
             can copy all of it. {link}\n\n`ferry public --off FOLDER` stops it."
        )
    };
    Ok(Answer::new(json!({ "public": open, "link": link }), text))
}
