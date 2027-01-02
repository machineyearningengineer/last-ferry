//! Passwords for reading this shelf in another app, such as KOReader. Each one is for one app and can be ended by itself. It
//! only reads the catalogue in `opds.rs`. It never opens your own page, a private line, or anything another ferry may ask.
//!
//! These apps can't speak over a private line, so what they send and get can be read by whoever can watch that network.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{hex, many, now},
    devices, disk, hear, komga, opds,
    share::Site,
    shelf::Shelf,
    sync,
    wire::Wire,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use ferry_core::{Print, name};
use ferry_integrations::{apps, komga as mihon, sync as place};
use md5::{Digest, Md5};
use serde_json::{Value, json};
use std::{io, net::IpAddr, path::Path, time::Duration};

/// Every password, for any shelf. What's kept can't be typed in, but it's as private as the rest.
const FILE: &str = "apps.json";
const MOST: usize = 50;
/// Typed on a small screen, so nothing in it looks like something else.
const LETTERS: &[u8; 31] = b"abcdefghjkmnpqrstuvwxyz23456789";
const LONG: usize = 16;
/// They all ask for a name too. Any will do.
const USER: &str = "ferry";

/// An app that showed a password.
pub(crate) struct App {
    /// It may see what you keep private.
    pub(crate) private: bool,
    /// What's kept of its password.
    key: String,
}
impl App {
    /// The app with this password, if it still works.
    fn with(site: &Site, key: String) -> Option<App> {
        let all = site.with(|shelf| mine(shelf, &site.home)).inspect_err(|e| eprintln!("ferry: {e}")).ok()?;
        let row = all.into_iter().find(|row| row["key"] == key.as_str())?;
        Some(App { private: row["private"] == true, key })
    }
    /// Fails if its password has ended. Ask inside a change, so nothing it says is kept after that.
    pub(crate) fn still(&self, shelf: &Shelf, home: &Path) -> R<()> {
        let works = mine(shelf, home)?.iter().any(|row| row["key"] == self.key.as_str());
        if works { Ok(()) } else { Err("an app's password ended before its place was saved".into()) }
    }
    /// The rest of what it's sending. Nothing, if its password ended before all of that was here.
    pub(crate) fn rest(&self, site: &Site, s: &mut impl Wire, kept: &mut Vec<u8>, size: u64) -> R<Option<Vec<u8>>> {
        let raw = hear::short(s, kept, size, PATIENCE)?;
        Ok(App::with(site, self.key.clone()).map(|_| raw))
    }
}
/// An app waits 5 seconds for an answer, so there's no use in waiting longer for the question.
const PATIENCE: Duration = Duration::from_secs(10);
/// What an app asked.
enum Wants {
    Catalogue(apps::Asked),
    Place(place::Asked),
    Mihon(mihon::Asked),
}
/// A question from an app that may ask it.
pub(crate) struct Heard {
    wants: Wants,
    app: App,
}
impl Heard {
    /// They may ask something else on this line.
    pub(crate) fn stay(&self) -> bool {
        match &self.wants {
            Wants::Catalogue(asked) => asked.stay,
            Wants::Place(asked) => asked.stay,
            Wants::Mihon(asked) => asked.stay,
        }
    }
    pub(crate) fn answer(&self, site: &Site, s: &mut impl Wire, who: IpAddr, kept: &mut Vec<u8>) -> io::Result<()> {
        match &self.wants {
            Wants::Catalogue(asked) => opds::serve(site, s, who, asked, &self.app),
            Wants::Place(asked) => sync::serve(site, s, kept, asked, &self.app),
            Wants::Mihon(asked) => komga::serve(site, s, who, kept, asked, &self.app),
        }
    }
}

fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of passwords for other apps", |row| {
        let text = |name: &str| row[name].as_str();
        text("name").is_some() && text("shelf").is_some() && text("key").and_then(Print::read).is_some()
    })
}
fn change<T>(home: &Path, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    let _turn = disk::turn(home, FILE)?;
    let mut all = rows(home)?;
    let done = how(&mut all)?;
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    Ok(done)
}
fn mine(shelf: &Shelf, home: &Path) -> R<Vec<Value>> {
    Ok(rows(home)?.into_iter().filter(|row| row["shelf"] == shelf.folder()).collect())
}
fn called(row: &Value) -> &str {
    row["name"].as_str().unwrap_or("")
}
/// Whether any app has a password for this shelf.
pub(crate) fn any(shelf: &Shelf, home: &Path) -> R<bool> {
    Ok(!mine(shelf, home)?.is_empty())
}
/// Ends all of them, for every shelf, even if the list can't be read.
pub(crate) fn end_all(home: &Path) -> R<bool> {
    disk::end_all(home, FILE, rows)
}

/// 16 letters, which is 79 bits. Nobody can guess that, even with the list in hand.
fn fresh() -> R<String> {
    let (mut out, mut some) = (String::new(), [0; 32]);
    while out.len() < LONG {
        getrandom::fill(&mut some).map_err(|_| "couldn't make a password")?;
        // 248 is 8 times 31. Past it, the first few letters would come up more often.
        let fair = some.iter().filter(|b| **b < 248).filter_map(|b| LETTERS.get(usize::from(b % 31)));
        out.extend(fair.take(LONG - out.len()).map(|b| char::from(*b)));
    }
    Ok(out)
}
/// What KOReader sends instead of the password when it syncs your place, and what Mihon's tracker gets as a cookie. MD5
/// protects nothing here: the password is too long to guess.
pub(crate) fn token(password: &str) -> String {
    hex(&Md5::digest(password.as_bytes()))
}
/// What's kept of a password: only the SHA-256 of that is written down.
fn kept(password: &str) -> Print {
    synced(&token(password))
}
fn synced(md5: &str) -> Print {
    Print::of(md5.as_bytes())
}
/// The password in what an app sent.
fn typed(basic: &str) -> Option<String> {
    let both = String::from_utf8(STANDARD.decode(basic).ok()?).ok()?;
    both.split_once(':').map(|(_, password)| password.to_string())
}
/// What an app is asking for, if it has a password that still works. Nothing else is said about why not, and it's looked up
/// for every question, so ending one works at once.
pub(crate) fn asked(site: &Site, head: &[u8]) -> Option<Heard> {
    // An app's own page on this computer has nothing here for anybody else.
    if site.pass.app && site.pass.out.is_none() {
        return None;
    }
    let (key, wants) = if let Some(asked) = apps::asked(head) {
        (kept(&typed(&asked.basic)?), Wants::Catalogue(asked))
    } else if let Some(asked) = place::asked(head) {
        (synced(&asked.key), Wants::Place(asked))
    } else {
        let asked = mihon::asked(head)?;
        let key = match &asked.key {
            mihon::Key::Password(password) => kept(password),
            mihon::Key::Token(token) => synced(token),
        };
        (key, Wants::Mihon(asked))
    };
    Some(Heard { wants, app: App::with(site, key.to_string())? })
}

const NAME: Need =
    Need { name: "name", kind: Kind::Text, must: true, says: "Which app or device it's for. Only you see this" };
pub(crate) const PASSWORD: Action = Action {
    name: "password",
    says: "Make a password for reading this shelf in another app, such as KOReader or Mihon, until you end it",
    needs: &[NAME, may("private", Kind::Yes, "Show it what you keep private too")],
    does: Does::Keys,
    run: password,
};
pub(crate) const PASSWORDS: Action = Action {
    name: "passwords",
    says: "Which other apps have a password for this shelf",
    needs: &[],
    does: Does::LooksFurther,
    run: passwords,
};
pub(crate) const REVOKE: Action = Action {
    name: "revoke",
    says: "End one app's password. It stops working at once. Chapters it downloaded stay there",
    needs: &[Need { says: "The name you gave it", ..NAME }],
    does: Does::Changes,
    run: revoke,
};

fn password(a: &Asked) -> R<Answer> {
    disk::sharing(a.home)?;
    let (shelf, app) = (a.shelf()?, name::clean(a.text("name").unwrap_or("")));
    let door = devices::door(&shelf)?.ok_or(
        "The app has to be able to reach this computer. Leave `ferry share --network FOLDER` running, then try again",
    )?;
    let address = format!("{}{}", door.split("/#").next().unwrap_or_default(), opds::PATH);
    let (password, private) = (fresh()?, a.yes("private"));
    change(a.home, |all| {
        let here = |row: &&Value| row["shelf"] == shelf.folder();
        if all.iter().filter(here).any(|row| called(row) == app) {
            let why = "has a password already. End it with `ferry revoke`, and then you can make another";
            return Err(format!("{app} {why}").into());
        }
        if all.iter().filter(here).count() >= MOST {
            return Err(format!("{MOST} apps have a password already. End one first").into());
        }
        let key = kept(&password).to_string();
        all.push(json!({ "shelf": shelf.folder(), "name": app, "made": now(), "key": key, "private": private }));
        Ok(())
    })?;
    let text = format!(
        "For {app}:\n  Catalogue: {address}\n  Name:      {USER}\n  Password:  {password}\n\nThe password isn't shown again. \
         Anybody who can watch this network can see it, and what {app} reads, so only use it on a network you trust. \
         `ferry revoke '{app}' FOLDER` ends it."
    );
    let data = json!({ "name": app, "address": address, "user": USER, "password": password, "private": private });
    Ok(Answer::new(data, text))
}
fn passwords(a: &Asked) -> R<Answer> {
    let all = mine(&a.shelf()?, a.home)?;
    let since = |row: &Value| match now().saturating_sub(row["made"].as_u64().unwrap_or(0)) / 86_400 {
        0 => "today".into(),
        days => format!("{} ago", many(days, "day")),
    };
    let line = |row: &Value| {
        let more = if row["private"] == true { ", and sees what you keep private" } else { "" };
        format!("{}, made {}{more}", called(row), since(row))
    };
    let text = if all.is_empty() {
        "No other app has a password. `ferry password NAME FOLDER` makes one".into()
    } else {
        all.iter().map(line).collect::<Vec<_>>().join("\n")
    };
    let row = |row: &Value| json!({ "name": row["name"], "made": row["made"], "private": row["private"] == true });
    Ok(Answer::new(json!({ "apps": all.iter().map(row).collect::<Vec<_>>() }), text))
}
fn revoke(a: &Asked) -> R<Answer> {
    let (shelf, app) = (a.shelf()?, name::clean(a.text("name").unwrap_or("")));
    let ended = change(a.home, |all| {
        let before = all.len();
        all.retain(|row| row["shelf"] != shelf.folder() || called(row) != app);
        Ok(before - all.len())
    })?;
    if ended == 0 {
        return Err(format!("{app} has no password here. `ferry passwords FOLDER` lists them").into());
    }
    let text = format!("{app}'s password has stopped working. Chapters it downloaded stay there");
    Ok(Answer::new(json!({ "ended": app }), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs};

    #[test]
    fn a_password_can_be_typed_and_never_repeats() {
        let all: BTreeSet<String> = (0..200).map(|_| fresh().unwrap()).collect();
        assert_eq!(all.len(), 200);
        assert!(all.iter().all(|one| one.len() == LONG && one.bytes().all(|b| LETTERS.contains(&b))));
        let used: BTreeSet<u8> = all.iter().flat_map(|one| one.bytes()).collect();
        assert_eq!(used.len(), LETTERS.len());
    }
    #[test]
    fn what_koreader_sends_to_sync_is_the_same_password() {
        // `printf ferry | md5`
        assert_eq!(kept("ferry"), Print::of(b"46171b077997b166bb30cf5494eff2f8"));
        assert_eq!(typed("ZmVycnk6YTpi").as_deref(), Some("a:b"));
        assert_eq!(typed("ZmVycnk="), None);
        assert_eq!(typed("!"), None);
    }
    #[test]
    fn a_stolen_key_ends_them_all_even_in_a_damaged_list() {
        let home = std::env::temp_dir().join(format!("ferry-apps-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        assert!(!end_all(&home).unwrap());
        let row = json!({ "shelf": "x", "name": "a", "key": kept("a").to_string(), "made": 1, "private": false });
        change(&home, |all| {
            all.push(row);
            Ok(())
        })
        .unwrap();
        assert!(end_all(&home).unwrap() && rows(&home).unwrap().is_empty());
        fs::write(home.join(FILE), "{ damaged").unwrap();
        assert!(rows(&home).is_err() && end_all(&home).unwrap() && rows(&home).unwrap().is_empty());
        fs::remove_dir_all(home).unwrap();
    }
}
