//! Pairing your devices, and swapping what you've read between them. There's no account: the devices are the account.
use crate::{
    R,
    action::{Answer, Asked},
    answers::{many, now},
    copy::link,
    line::{Line, Place},
    ours::{self, Closed, Device, Folder, Ours, Spot},
    shelf::Shelf,
};
use ferry_core::{
    Print,
    http::{Request, Thing},
};
use serde_json::json;
use std::{fmt::Write, net::TcpStream, path::Path, thread, time::Duration};

/// How long a pairing link works for.
const MINUTES: u64 = 10;

/// How often devices that can reach each other swap what's new. If nothing is, it's one small question.
const OFTEN: Duration = Duration::from_secs(60);

/// Keeps swapping, for as long as this ferry is up. `door` says where it is now, if others can reach it.
pub(crate) fn keep_up(shelf: &Shelf, home: &Path, door: impl Fn() -> Option<String>) {
    loop {
        if let Err(e) = once(shelf, home, door()) {
            eprintln!("ferry: {e}");
        }
        thread::sleep(OFTEN);
    }
}
fn once(shelf: &Shelf, home: &Path, door: Option<String>) -> R<()> {
    shelf.set("door", door.as_deref().unwrap_or_default())?;
    let Some(ours) = ours::ours(home)? else { return Ok(()) };
    door.map_or(Ok(()), |door| here(shelf, &door))?;
    round(shelf, &ours).map(drop)
}
/// What only one of your own devices may ask, on a private line. Nothing, if it's not that. `note` is the last one we
/// closed for this guest, because they ask about it first and for it next.
pub(crate) fn answer(
    shelf: &Shelf,
    home: &Path,
    asked: &Request,
    note: &mut Option<Closed>,
    body: impl FnOnce(u64) -> R<Vec<u8>>,
) -> R<Option<Vec<u8>>> {
    Ok(match asked.thing {
        Some(Thing::Pair(once)) if !asked.only_head => paired(shelf, home, once)?,
        Some(Thing::Newest(key)) => {
            let Some(ours) = ours::ours(home)?.filter(|ours| ours.name() == key) else { return Ok(None) };
            if let Some(size) = asked.gives {
                shelf.hear(&ours.open(body(size)?)?)?;
                return Ok(Some(vec![]));
            }
            Some(note.insert(ours.close(&shelf.facts()?)?).notice.clone())
        }
        Some(Thing::File(print)) => note.as_ref().filter(|n| n.print == print).map(|n| n.note.clone()),
        _ => None,
    })
}

/// Tells your other devices where this one is. Only when it changed, or every start would look like news.
fn here(shelf: &Shelf, link: &str) -> R<()> {
    let (_, key) = link.split_once('#').ok_or("a link has a key")?;
    let name = rustix::system::uname().nodename().to_string_lossy().trim_end_matches(".local").to_string();
    for (what, value) in [("ferry", link), ("name", &name)] {
        shelf.say(key.as_bytes(), what, value)?;
    }
    Ok(())
}
type Each<T> = Vec<(String, R<T>)>;
/// Every place your notes can be: the devices that said where they are, and a folder if you chose one.
fn everywhere(shelf: &Shelf) -> R<Each<Box<dyn Spot>>> {
    let mine = shelf.own("door")?.and_then(|link| Some(link.split_once('#')?.1.to_string()));
    let mut all: Each<Box<dyn Spot>> = vec![];
    for (key, link) in shelf.devices()? {
        if Some(&key) != mine.as_ref() {
            let name = shelf.said_of(key.as_bytes(), "name")?.unwrap_or_else(|| link.clone());
            all.push((name, Device::at(&link).map(|to| Box::new(to) as _)));
        }
    }
    if let Some(folder) = shelf.own("notes")?.filter(|f| !f.is_empty()) {
        all.push((folder.clone(), Ok(Box::new(Folder(folder.into())))));
    }
    Ok(all)
}
/// Swaps with everybody who's there. Somebody who isn't will hear it later, or from somebody else.
fn round(shelf: &Shelf, ours: &Ours) -> R<Each<usize>> {
    Ok(everywhere(shelf)?
        .into_iter()
        .map(|(name, to)| (name, to.and_then(|mut to| ours.swap(shelf, to.as_mut()))))
        .collect())
}

pub(crate) fn pair(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let door = shelf.own("door")?.filter(|link| {
        let near = link.rsplit_once('#').and_then(|(at, _)| at.trim_end_matches('/').rsplit_once(':')?.1.parse().ok());
        near.is_some_and(|port| {
            TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_ok()
        })
    });
    let door = door.ok_or(
        "Your other device has to be able to reach this one. Leave `ferry share --network` running, then try again",
    )?;
    if a.yes("again") {
        // Whoever isn't paired again stops hearing, and nobody goes looking for them.
        for (key, _) in shelf.devices()?.into_iter().filter(|(_, link)| *link != door) {
            shelf.say(key.as_bytes(), "ferry", "")?;
        }
    }
    ours::secret(a.home, a.yes("again"))?;
    here(&shelf, &door)?;
    let mut once = [0; 32];
    getrandom::fill(&mut once).map_err(|_| "couldn't make a link")?;
    let once = Print::from_bytes(once);
    let until = now() + MINUTES * 60;
    shelf.set("pair", &format!("{} {until}", Print::of(once.as_bytes())))?;
    let (at, key) = door.split_once("/#").ok_or("a link has a key")?;
    let join = format!("{at}/?pair={once}#{key}");
    let text =
        format!("On your other device, within {MINUTES} minutes:\n  ferry join '{join}' FOLDER\n\nIt works once.");
    Ok(Answer::new(json!({ "link": join, "until": until }), text))
}
/// What to give whoever comes with a pairing link. Asking uses it up.
fn paired(shelf: &Shelf, home: &Path, once: Print) -> R<Option<Vec<u8>>> {
    let kept = shelf.own("pair")?.unwrap_or_default();
    let fits = kept.split_once(' ').is_some_and(|(print, until)| {
        print == Print::of(once.as_bytes()).to_string() && until.parse().is_ok_and(|until: u64| now() < until)
    });
    // Whoever deletes it first gets in, so two people with one link can't both.
    if fits && shelf.used(&kept)? { ours::secret(home, false).map(Some) } else { Ok(None) }
}
pub(crate) fn join(a: &Asked) -> R<Answer> {
    let wrong = "That isn't a pairing link. Copy the whole line that `ferry pair` printed";
    let (at, rest) = a.text("link").and_then(|l| l.split_once("/?pair=")).ok_or(wrong)?;
    let (once, key) = rest.split_once('#').ok_or(wrong)?;
    let (once, door) = (Print::read(once).ok_or(wrong)?, format!("{at}/#{key}"));
    let shelf = a.shelf()?;
    let to: Place = link(&door)?;
    let secret = Line::new(to).get(Thing::Pair(once), 32);
    let secret = secret.map_err(|e| format!("Couldn't pair: {e}. A link works once, and for {MINUTES} minutes"))?;
    let ours = ours::join(a.home, &secret)?;
    let heard = ours.swap(&shelf, &mut Device::at(&door)?)?;
    let name = shelf.said_of(key.as_bytes(), "name")?.unwrap_or_else(|| "your other device".into());
    let text = format!("Paired with {name}. {} came across", many(heard as u64, "thing"));
    Ok(Answer::new(json!({ "with": name, "heard": heard }), text))
}
pub(crate) fn sync(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    if let Some(folder) = a.text("folder") {
        let at = if folder.is_empty() { String::new() } else { std::fs::canonicalize(folder)?.display().to_string() };
        ours::secret(a.home, false)?;
        shelf.set("notes", &at)?;
    }
    let ours = ours::ours(a.home)?.ok_or("Only this device is yours so far. `ferry pair` adds another")?;
    let (mut text, mut all, mut well) = (String::new(), vec![], true);
    for (name, how) in round(&shelf, &ours)? {
        let (heard, why) = match how {
            Ok(heard) => (Some(heard), String::new()),
            Err(e) => (None, e.to_string()),
        };
        well &= heard.is_some();
        let said = heard.map_or_else(|| format!("not now: {why}"), |n| format!("{} new", many(n as u64, "thing")));
        writeln!(text, "{name}: {said}")?;
        all.push(json!({ "name": name, "heard": heard, "why": why }));
    }
    if all.is_empty() {
        text = "Nobody else to ask yet".into();
    }
    Ok(Answer { well, ..Answer::new(json!({ "devices": all }), text.trim_end().into()) })
}
