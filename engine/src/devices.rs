//! Pairing your devices, and swapping what you've read between them. There's no account: the devices are the account.
use crate::{
    R,
    action::{Answer, Asked},
    alone,
    answers::{many, now},
    copy::{Copier, Done, KEEP, link},
    disk, everywhere, gone,
    invite::SCHEME,
    known,
    ours::{self, Closed, Device, Folder, Ours},
    shelf::Shelf,
    sign, typed,
    way::Way,
    whoami,
};
use ferry_core::{
    Print, PublicKey,
    http::{Caller, Request, Thing},
};
use serde_json::json;
use std::{fmt::Write, net::TcpStream, path::Path, time::Duration};

pub(crate) const DAY: u64 = 24 * 60 * 60;
/// What a device says if it knows when it shares its folder with another one, with the day it last said so.
pub(crate) const LOOKS: &str = "alone";
/// How long a pairing link works for.
pub(crate) const MINUTES: u64 = 10;

/// How often devices that can reach each other swap what's new. If nothing is, it's one small question.
const OFTEN: Duration = Duration::from_secs(60);

/// Keeps swapping, for as long as this ferry is up. `door` says where it is now, if others can reach it.
pub(crate) fn keep_up(shelf: &Shelf, home: &Path, door: impl Fn() -> Option<String>, carry: impl Fn()) {
    let mut seen = 0;
    loop {
        if let Err(e) = once(shelf, home, door()) {
            eprintln!("ferry: {e}");
        }
        carry();
        everywhere::rest(&mut seen, OFTEN);
    }
}
pub(crate) fn once(shelf: &Shelf, home: &Path, door: Option<String>) -> R<()> {
    shelf.set("door", door.as_deref().unwrap_or_default())?;
    gone::settle(shelf)?;
    let Some(ours) = ours::ours(home)? else { return Ok(()) };
    let copier = Copier { shelf, home, keep: KEEP, say: &|_| {} };
    round(shelf, home, &ours, Some(&copier), false).map(drop)
}
/// What only one of your own devices may ask, or one that's being paired. Nothing, if it's not that. `note` is the last one we
/// closed for this guest, because they ask about it first and for it next.
pub(crate) fn answer(
    shelf: &Shelf,
    home: &Path,
    asked: &Request,
    caller: Caller,
    note: &mut Option<Closed>,
    body: impl FnOnce(u64) -> R<Vec<u8>>,
) -> R<Option<Vec<u8>>> {
    if !matches!(caller, Caller::Mine | Caller::Pairing) {
        return Ok(None);
    }
    Ok(match asked.may(caller) {
        Some(Thing::Pair(once)) if !asked.only_head => paired(shelf, home, once)?,
        Some(Thing::Newest(key)) => {
            let Some(ours) = ours::ours(home)?.filter(|ours| ours.name() == key) else { return Ok(None) };
            if let Some(size) = asked.gives {
                let news = shelf.hear(&ours.open(body(size)?)?)?;
                if news > 0 {
                    everywhere::nudge();
                }
                settle(shelf, home)?;
                return Ok(Some(vec![]));
            }
            Some(note.insert(ours.close(&shelf.facts()?)?).notice.clone())
        }
        Some(Thing::File(print)) => note.as_ref().and_then(|n| n.note(&print).cloned()),
        _ => None,
    })
}

/// Tells your other devices what this one is called, and where it is if they can reach it. Only when that changed, or every
/// start would look like news.
fn here(shelf: &Shelf, home: &Path) -> R<String> {
    let me = whoami::device(home)?;
    if shelf.own("me")?.as_ref() != Some(&me) {
        shelf.set("me", &me)?;
    }
    // An app says what its device is called, because a phone tells programs it's called “localhost”.
    let name = shelf
        .own("called")?
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| rustix::system::uname().nodename().to_string_lossy().trim_end_matches(".local").to_string());
    shelf.say(me.as_bytes(), "name", if name.is_empty() { "A device" } else { &name })?;
    // The others only count on what's here if this device looks for anybody else in its folder. An older Ferry doesn't, and
    // it leaves the day a newer one said so as it was. That's why this is said before the day it was last on.
    // The folder may be on a drive that isn't there now, and then it's tried again before it matters.
    let today = (now() / DAY).to_string();
    let _ = alone::stay(shelf, &me, false);
    shelf.say(me.as_bytes(), LOOKS, &today)?;
    // Once a day, so the others can say when this one was last on.
    shelf.say(me.as_bytes(), "on", &today)?;
    if let Some(door) = shelf.own("door")?.filter(|door| !door.is_empty()) {
        shelf.say(me.as_bytes(), "ferry", &door)?;
    }
    everywhere::here(shelf, &me)?;
    Ok(me)
}
/// Somewhere our notes can be, and how it went there.
struct Met {
    /// Its key, because two phones can both be called “iPhone”. A folder's is where it is.
    id: String,
    name: String,
    /// A phone has none, because nobody can call it. It calls the others.
    link: Option<String>,
    heard: Option<R<usize>>,
    /// How many days ago it was last on, as far as anybody has told us.
    on: Option<u64>,
    /// How much came onto this shelf from theirs.
    listed: usize,
    /// How much of theirs couldn't be read.
    unreadable: usize,
}
/// Swaps with everybody who's there: the devices that said where they are, and a folder if you chose one. Somebody who
/// isn't there will hear it later, or from somebody else. Everything they have is listed if `all`, and otherwise only what
/// comes here whole.
fn round(shelf: &Shelf, home: &Path, ours: &Ours, shelves: Option<&Copier>, all_of: bool) -> R<Vec<Met>> {
    let (me, mut all) = (here(shelf, home)?, vec![]);
    let shares = shelf.own("door")?.is_some_and(|door| !door.is_empty());
    let mine = if shares { Some(disk::key(home)?.public()) } else { None };
    let twin = |theirs: &String| mine.is_some() && link(theirs).ok().map(|place| place.by) == mine;
    for (key, name) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        let mut link = shelf.said_of(key.as_bytes(), "ferry")?;
        let on = shelf.said_of(key.as_bytes(), "on")?.and_then(|day| day.parse().ok());
        let on = on.map(|day: u64| (now() / DAY).saturating_sub(day));
        // Two copies of one ferry sign with the same key, so whoever follows it would see them overtake each other.
        if link.as_ref().is_some_and(twin) {
            let heard = Some(Err("it has the same key as this one, so only share from one of them".into()));
            all.push(Met { id: key, name, link, heard, on, listed: 0, unreadable: 0 });
            continue;
        }
        let mut heard = None;
        if let Some(said) = link.take() {
            let (at, how) = everywhere::reach(shelf, ours, &key, &said)?;
            (link, heard) = (how.is_some().then_some(at), how);
        }
        if let (Some(link), Some(Ok(_))) = (link.as_ref().and_then(|text| self::link(text).ok()), &heard) {
            known::not_a_guest(home, link.by)?;
        }
        let mut done = Done::default();
        if let (Some(copier), Some(link), Some(Ok(_))) = (shelves, &link, &heard)
            && let Err(e) = copier.pull_mine(&key, link, all_of, &mut done)
        {
            heard = Some(Err(e));
        }
        all.push(Met { id: key, name, link, heard, on, listed: done.queued, unreadable: done.unreadable.len() });
    }
    if let Some(folder) = shelf.own("notes")?.filter(|f| !f.is_empty()) {
        let heard = Some(ours.swap(shelf, &mut Folder::new(folder.clone().into())));
        all.push(Met { id: folder.clone(), name: folder, link: None, heard, on: None, listed: 0, unreadable: 0 });
    }
    settle(shelf, home)?;
    Ok(all)
}

/// Before putting anything from one of your own devices on this shelf, hears what you keep private there. Otherwise it would
/// be shared from here until the next swap. Ask once you have its list, or that could hold something newer than what you heard.
pub(crate) fn hear_first(shelf: &Shelf, home: &Path, link: &str) -> R<()> {
    let Some(ours) = ours::ours(home)? else { return Ok(()) };
    if !known::place(home, link)?.way.is_some_and(|way| way.caller == Caller::Mine) {
        return Ok(());
    }
    let heard = Device::at(link, &ours).and_then(|mut there| ours.swap(shelf, &mut there));
    // Anybody we have no invitation from looks like it could be ours, so only one we know has to answer. It's known by its
    // key, because its address can change.
    match heard {
        Err(e) if is_ours(shelf, link)? => Err(e),
        Err(_) => Ok(()),
        Ok(_) => settle(shelf, home),
    }
}
/// Whether the ferry at this link is one of your devices.
fn is_ours(shelf: &Shelf, at: &str) -> R<bool> {
    let by = link(at)?.by;
    for (key, _) in shelf.devices()? {
        let theirs = shelf.said_of(key.as_bytes(), "ferry")?;
        if theirs.and_then(|at| link(&at).ok()).is_some_and(|at| at.by == by) {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Does what your other devices said. If one of them hid something, the shelf is signed again now, because until then the
/// people you invited are told there isn't one. If one of them brought something back, whoever said so asks for it next.
fn settle(shelf: &Shelf, home: &Path) -> R<()> {
    let back = gone::settle(shelf)?;
    let signs = shelf.own("signer")?.is_some() && (back || shelf.own("newest")?.is_none());
    if signs { sign::refresh(shelf, home) } else { Ok(()) }
}
/// Whoever isn't paired again stops hearing, and nobody goes looking for them.
fn part(shelf: &Shelf, home: &Path) -> R<()> {
    for (key, _) in shelf.devices()? {
        shelf.say(key.as_bytes(), "ferry", "")?;
        shelf.say(key.as_bytes(), "name", "")?;
    }
    // One that's only invited from now on sees a shelf with an older number. A new one has a later number.
    shelf.unlist()?;
    settle(shelf, home)
}
/// Who this device would stop sharing with if it joined the one at `to`. Nobody, if that's one of them already: then it's
/// the one that started again.
fn leaving(shelf: &Shelf, home: &Path, to: PublicKey) -> R<Vec<String>> {
    if ours::ours(home)?.is_none() {
        return Ok(vec![]);
    }
    let (me, mut others) = (whoami::device(home)?, vec![]);
    for (key, name) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        let at = shelf.said_of(key.as_bytes(), "ferry")?;
        if at.and_then(|at| link(&at).ok()).is_some_and(|at| at.by == to) {
            return Ok(vec![]);
        }
        others.push(name);
    }
    others.extend(shelf.own("notes")?.filter(|folder| !folder.is_empty()));
    Ok(others)
}
/// Where others can reach this ferry, if it's up and they can.
pub(crate) fn door(shelf: &Shelf) -> R<Option<String>> {
    Ok(shelf.own("door")?.filter(|link| {
        let near = link.rsplit_once('#').and_then(|(at, _)| at.trim_end_matches('/').rsplit_once(':')?.1.parse().ok());
        near.is_some_and(|port| {
            TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_ok()
        })
    }))
}
pub(crate) fn pair(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let door = door(&shelf)?.ok_or(
        "Leave `ferry share --network FOLDER` running in another terminal. Use the same shelf folder for both commands",
    )?;
    if a.yes("again") {
        part(&shelf, a.home)?;
    }
    ours::secret(a.home, a.yes("again"))?;
    here(&shelf, a.home)?;
    let mut once = [0; 32];
    getrandom::fill(&mut once).map_err(|_| "couldn't make a link")?;
    let once = Print::from_bytes(once);
    let until = now() + MINUTES * 60;
    shelf.set("pair", &format!("{} {until} {}", Way::from_link(Caller::Pairing, once).key(), group(a.home)?))?;
    // It never starts with http, because a browser would send the secret part where anybody on the network can read it.
    let (at, key) = door.strip_prefix("http://").and_then(|door| door.split_once("/#")).ok_or("a link has a key")?;
    let join = format!("{SCHEME}{at}/?pair={once}#{key}");
    let typed = typed::show(&shelf, &door)?;
    let short = typed.as_ref().map_or(String::new(), |code| format!("\n\nOr type {code} there, on the same network."));
    let text = format!(
        "On your other device, within {MINUTES} minutes:\n  ferry join '{join}' FOLDER{short}\n\nIt works once."
    );
    Ok(Answer::new(json!({ "link": join, "until": until, "typed": typed }), text))
}
/// Which devices a pairing link is for. When they start again with a new secret, the links they made end too.
fn group(home: &Path) -> R<String> {
    Ok(ours::way(home)?.map_or(String::new(), |way| Print::of(way.key().as_bytes()).to_string()))
}
/// The pairing link that somebody could still use.
pub(crate) fn waiting(shelf: &Shelf, home: &Path) -> R<Option<Way>> {
    let kept = shelf.own("pair")?.unwrap_or_default();
    let [print, until, whose] = kept.split(' ').collect::<Vec<_>>()[..] else { return Ok(None) };
    let fits = until.parse().is_ok_and(|until: u64| now() < until) && whose == group(home)?;
    Ok(Print::read(print).filter(|_| fits).map(|key| Way::new(Caller::Pairing, key)))
}
/// What to give whoever comes with a pairing link. Asking uses it up.
fn paired(shelf: &Shelf, home: &Path, once: Print) -> R<Option<Vec<u8>>> {
    let kept = shelf.own("pair")?.unwrap_or_default();
    let fits = waiting(shelf, home)? == Some(Way::from_link(Caller::Pairing, once));
    // Whoever deletes it first gets in, so two people with one link can't both.
    if fits && shelf.used(&kept)? { ours::secret(home, false).map(Some) } else { Ok(None) }
}
pub(crate) fn join(a: &Asked) -> R<Answer> {
    let (shelf, mut others) = (a.shelf()?, vec![]);
    let go = |by| {
        others = leaving(&shelf, a.home, by)?;
        Ok(others.is_empty() || a.yes("again"))
    };
    let Some((by, door, secret)) = typed::found(a.text("link").unwrap_or_default().trim(), go)? else {
        let text = format!(
            "Not paired. This device already shares what you've read with {}, and it would stop. To leave them for this \
             one, add --again",
            others.join(", ")
        );
        return Ok(Answer { well: false, ..Answer::new(json!({ "with": null, "heard": 0, "others": others }), text) });
    };
    let ours = ours::join(a.home, &secret)?;
    known::not_a_guest(a.home, by)?;
    if !others.is_empty() {
        part(&shelf, a.home)?;
        shelf.set("notes", "")?;
    }
    here(&shelf, a.home)?;
    let heard = ours.swap(&shelf, &mut Device::at(&door, &ours)?)?;
    settle(&shelf, a.home)?;
    let name = shelf.device_at(&door)?.unwrap_or_else(|| "your other device".into());
    let text = format!("Paired with {name}. {} came across", many(heard as u64, "thing"));
    Ok(Answer::new(json!({ "with": name, "heard": heard, "others": [] }), text))
}
pub(crate) fn sync(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    everywhere::choose(&shelf, a)?;
    if let Some(folder) = a.text("folder") {
        let at = if folder.is_empty() { String::new() } else { std::fs::canonicalize(folder)?.display().to_string() };
        ours::secret(a.home, false)?;
        shelf.set("notes", &at)?;
    }
    let copier = Copier { shelf: &shelf, home: a.home, keep: KEEP, say: a.say };
    let shelves = a.yes("shelves").then_some(&copier);
    let met = ours::ours(a.home)?.map_or(Ok(vec![]), |ours| round(&shelf, a.home, &ours, shelves, true))?;
    let (mut text, mut all, mut well) = (String::new(), vec![], true);
    let mut news = 0;
    for Met { id, name, link, heard, on, listed, unreadable } in met {
        let why = heard.as_ref().and_then(|how| how.as_ref().err()).map(ToString::to_string);
        well &= why.is_none();
        let heard = heard.and_then(Result::ok);
        if listed > 0 || heard.is_some_and(|n| n > 0) {
            news = shelf.tick()?;
        }
        let said = match (&why, heard) {
            (Some(why), _) => format!("not now: {why}"),
            (None, Some(n)) => format!("{} new", many(n as u64, "thing")),
            (None, None) => "it calls here by itself".into(),
        };
        let odd =
            if unreadable > 0 { format!(", {} can't be read", many(unreadable as u64, "work")) } else { "".into() };
        writeln!(text, "{name}: {said}{odd}")?;
        all.push(
            json!({ "id": id, "name": name, "link": link, "heard": heard, "on": on, "listed": listed, "unreadable": unreadable, "why": why }),
        );
    }
    let (rest, short) = everywhere::offers(&shelf, &whoami::device(a.home)?, KEEP)?;
    if all.is_empty() {
        text = "Only this device is yours so far. Run `ferry pair FOLDER` to add another".into();
    }
    Ok(Answer {
        well,
        ..Answer::new(
            json!({ "devices": all, "news": news, "bring": everywhere::brought(&shelf)?, "rest": rest, "short": short }),
            text.trim_end().into(),
        )
    })
}
