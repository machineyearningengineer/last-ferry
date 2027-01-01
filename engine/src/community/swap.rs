//! Swapping what's said with whoever keeps a community. It can stop anywhere and be done again: only what's missing goes
//! either way. Nobody waits for a host that's away.
use super::{
    call::{Call, No, place},
    change, dir, find, here, is, key, rows, set, word,
};
use crate::{
    R,
    answers::now,
    discussion::{
        Folder,
        managed::{self, ALL, MOST, Message},
    },
    disk,
    line::Place,
    shelf::Shelf,
    way::Way,
};
use ferry_core::{
    Print, PublicKey,
    http::{Caller, Thing},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// How long one community gets. What's left is swapped next time.
const MOST_TIME: Duration = Duration::from_secs(30);
/// Looking up a name can take longer than that, and nothing can stop it.
const GRACE: Duration = Duration::from_secs(5);
const OFTEN: Duration = Duration::from_secs(60);
/// The most decisions there can be, so a host can't fill a disk. Messages have a limit of their own.
const DECISIONS: usize = 4096;

/// How it went with one community.
#[derive(Default)]
pub(super) struct Went {
    pub(super) sent: u64,
    pub(super) got: u64,
}
fn to(row: &Value) -> R<Place> {
    let way = Print::read(word(row, "key")).ok_or("The list of your communities is damaged")?;
    place(word(row, "host"), word(row, "by"), Way::new(Caller::Member, way))
}
/// Swaps with each of these at once, and answers in time whoever is away. Nothing means it ran out of time.
pub(super) fn all(home: &Path, some: Vec<PublicKey>) -> Vec<(PublicKey, Option<Went>)> {
    let until = Instant::now() + MOST_TIME + GRACE;
    let going: Vec<_> = some
        .into_iter()
        .map(|community| {
            let (tell, hear) = mpsc::channel();
            let home = home.to_path_buf();
            thread::spawn(move || {
                let went = one(&home, community).inspect_err(|e| eprintln!("ferry: {e}"));
                let _ = tell.send(went.unwrap_or_default());
            });
            (community, hear)
        })
        .collect();
    let wait = |hear: mpsc::Receiver<Went>| hear.recv_timeout(until.saturating_duration_since(Instant::now()));
    going.into_iter().map(|(community, hear)| (community, wait(hear).ok())).collect()
}
fn one(home: &Path, community: PublicKey) -> R<Went> {
    let start = Instant::now();
    let at = dir(home, community);
    disk::make(&at)?;
    // Two at once would do the same work twice. Whoever comes second finds what the first one brought.
    let turn = fs::File::create(at.join("swap.lock"))?;
    while turn.try_lock().is_err() {
        if start.elapsed() > MOST_TIME {
            return Ok(Went::default());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let row = find(home, community)?;
    if row["mine"] == true {
        return Ok(Went::default());
    }
    let mut went = Went::default();
    let done = swap(home, community, &row, MOST_TIME.saturating_sub(start.elapsed()), &mut went);
    let state = match &done {
        Ok(()) => "ok",
        Err(e) if e.is::<No>() => "ended",
        Err(_) => "away",
    };
    set(home, community, |row| row["state"] = json!(state))?;
    done.map(|()| went)
}
fn swap(home: &Path, community: PublicKey, row: &Value, most: Duration, went: &mut Went) -> R<()> {
    let talk = Folder::managed(home, community)?;
    let mut call = Call::open(&to(row)?, most)?;
    call.sit(&talk.key()?)?;
    let said = call.about()?;
    if said.community != community {
        return Err("Whoever answered keeps another community".into());
    }
    let members = said.all["members"].as_u64();
    set(home, community, |row| {
        (row["name"], row["about"]) = (json!(said.name), json!(said.about));
        (row["members"], row["reached"]) = (json!(members), json!(now()));
    })?;
    // They were reached. Whatever stops us after this is carried on with next time.
    let rest = fetch(&talk, &mut call, &said.all, went).and_then(|()| send(&talk, &mut call, &said.all, went));
    let _ = rest.inspect_err(|e| eprintln!("ferry: {} isn't all swapped yet: {e}", said.name));
    Ok(())
}
fn ids(said: &Value, of: &str, most: usize) -> Vec<Print> {
    let all = said[of].as_array().into_iter().flatten();
    all.filter_map(|id| Print::read(id.as_str()?)).take(most).collect()
}
/// What they have and we don't. It's checked as if a stranger sent it, because the host may not be honest.
fn fetch(talk: &Folder, call: &mut Call, said: &Value, went: &mut Went) -> R<()> {
    let here: BTreeSet<_> = talk.decisions()?.into_iter().map(|(id, _)| id).collect();
    let mut new = vec![];
    let all = ids(said, "decisions", DECISIONS).into_iter().filter(|id| !here.contains(id));
    let whole = all.into_iter().try_for_each(|id| -> R<()> {
        let sent = call.get(Thing::Talk(Some(id)), MOST)?.ok_or("a decision is missing")?;
        new.push(managed::open(&sent).ok_or("a decision is damaged")?.1.to_vec());
        Ok(())
    });
    // What came is kept even if the line broke. A wrong one stops the ones after it, but what people said still comes.
    let _ = talk.follow(&new).inspect_err(|e| eprintln!("ferry: {e}"));
    whole?;
    let here = talk.messages()?;
    let missing = ids(said, "messages", ALL).into_iter().filter(|id| !here.contains_key(id));
    for id in missing.take(ALL.saturating_sub(here.len())) {
        let Some(sent) = call.get(Thing::Talk(Some(id)), MOST)? else { continue };
        let Some((hint, raw)) = managed::open(&sent) else { continue };
        let Some(message) = Message::read(raw, talk.community()).filter(|m| m.id == id) else { continue };
        match talk.keep(&message, &hint, raw) {
            Ok(()) => went.got += 1,
            Err(e) => eprintln!("ferry: {e}"),
        }
    }
    Ok(())
}
/// What we said and they don't have, oldest first, so an answer never comes before what it's about.
fn send(talk: &Folder, call: &mut Call, said: &Value, went: &mut Went) -> R<()> {
    let theirs: BTreeSet<_> = ids(said, "messages", usize::MAX).into_iter().collect();
    let me = talk.key()?.public();
    let mut ours = vec![];
    for (id, path) in talk.messages()? {
        if theirs.contains(&id) {
            talk.waits(id, false)?;
        } else if let Some(m) = Message::read(&fs::read(&path)?, talk.community()).filter(|m| m.by == me) {
            ours.push((m.number, id, path));
        }
    }
    ours.sort();
    for (_, id, path) in ours {
        talk.waits(id, true)?;
        // One they turn away never holds up the next.
        if call.give(Thing::Talk(Some(id)), &Folder::wrapped(&path)?)?["kept"] == true {
            talk.waits(id, false)?;
            went.sent += 1;
        }
    }
    Ok(())
}
/// Writes down a community we're joining, or a new link to one we're in, and gives back what was there. With nothing to
/// write, it's forgotten.
pub(super) fn put(home: &Path, community: PublicKey, new: Option<Value>) -> R<Option<Value>> {
    change(home, |all| {
        let was = all.iter().position(|row| is(row, community)).map(|at| all.remove(at));
        if new.is_some() && all.iter().filter(|row| here(row)).count() >= super::MOST {
            return Err(format!("You're in {} communities already. Leave one first", super::MOST).into());
        }
        all.extend(new);
        Ok(was)
    })
}
/// The ones somebody else keeps.
pub(super) fn theirs(home: &Path, ended: bool) -> R<Vec<PublicKey>> {
    let all = rows(home)?.into_iter().filter(|row| row["mine"] != true && (ended || word(row, "state") != "ended"));
    Ok(all.filter_map(|row| key(&row, "community")).collect())
}
/// Swaps now and then, for as long as a folder is open.
pub(crate) fn keep(_: &Shelf, home: &Path, open: &dyn Fn() -> bool) {
    let mut wait = Duration::from_secs(5);
    loop {
        thread::sleep(wait);
        if !open() {
            return;
        }
        if disk::sharing(home).is_ok() {
            let some = theirs(home, false).inspect_err(|e| eprintln!("ferry: {e}")).unwrap_or_default();
            all(home, some);
        }
        wait = OFTEN;
    }
}
