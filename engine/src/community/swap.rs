//! Swapping what's said with whoever keeps a community. It can stop anywhere and be done again: only what's missing goes
//! either way. Nobody waits for a host that's away.
use super::{
    call::{Call, No, place},
    change, dir, find, here, is, key, notes, rows, set, word,
};
use crate::{
    R,
    answers::now,
    discussion::{
        Folder, Refused,
        managed::{self, ALL, MOST},
        straight,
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
/// One that ended is asked this seldom, in seconds, because the host may have taken that back.
const SELDOM: u64 = 60 * 60;
/// The most decisions there can be, so a host can't fill a disk. Messages have a limit of their own.
const DECISIONS: usize = 4096;
/// How many of them are fetched before they're kept.
const AT_ONCE: usize = 512;
/// What's been fetched gets this long to be kept, even at the very end.
const LAST: Duration = Duration::from_secs(2);
/// How many that weren't kept are tried again in one go.
const AGAIN: usize = 16;

/// How it went with one community.
#[derive(Default)]
pub(super) struct Went {
    pub(super) sent: u64,
    pub(super) got: u64,
    /// How many of our comments are hidden there, once we know.
    hidden: Option<usize>,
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
        Ok(true) => "ok",
        Ok(false) => "partly",
        Err(e) if e.is::<No>() => "ended",
        Err(_) => "away",
    };
    let no = done.as_ref().err().and_then(|e| e.downcast_ref::<No>());
    set(home, community, |row| {
        (row["state"], row["tried"]) = (json!(state), json!(now()));
        // Whoever is away says nothing new, and whoever let us in said it already.
        if let Some(No(_, said)) = no {
            row["removed"] = said.as_ref().map_or(Value::Null, |said| removal(&said["removed"]));
        }
        if let Some(hidden) = went.hidden {
            row["hidden"] = json!(hidden);
        }
    })?;
    done.map(|_| went)
}
/// What they say about removing us. An older Ferry only says that it did.
fn removal(said: &Value) -> Value {
    let why = said["why"].as_str().map(|why| straight(why).chars().take(200).collect::<String>());
    json!({ "decision": notes::print(said, "decision"), "when": said["when"].as_u64(), "why": why })
}
/// Says whether everything went both ways.
fn swap(home: &Path, community: PublicKey, row: &Value, most: Duration, went: &mut Went) -> R<bool> {
    let (start, place, talk) = (Instant::now(), to(row)?, Folder::managed(home, community)?);
    let me = talk.key()?;
    let ring = |most: Duration| -> R<Call> {
        let left = most.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err("there was no time left".into());
        }
        let mut call = Call::open(&place, left)?;
        if let Err(e) = call.sit(&me) {
            // Somebody who was removed can still ask the host to think again.
            if let Some(No(_, Some(said))) = e.downcast_ref() {
                let sent = notes::send(home, &talk, &mut call, said, true);
                _ = sent.inspect_err(|e| eprintln!("ferry: an appeal wasn't sent: {e}"));
            }
            return Err(e);
        }
        Ok(call)
    };
    let hear = |call: &mut Call| -> R<Value> {
        let said = call.about()?;
        if said.community != community {
            return Err("Whoever answered keeps another community".into());
        }
        let members = said.all["members"].as_u64();
        set(home, community, |row| {
            (row["name"], row["about"]) = (json!(said.name), json!(said.about));
            row["reached"] = json!(now());
            // Somebody who was banned isn't told, so it stays what it was.
            if let Some(members) = members {
                row["members"] = json!(members);
            }
            // Somebody who was banned and still has an invitation hears it here.
            let removed = &said.all["removed"];
            row["removed"] = if removed.is_object() { removal(removed) } else { Value::Null };
        })?;
        Ok(said.all)
    };
    // What we said goes first and gets half the time, so neither side's backlog holds up the other. Once they've been
    // reached, whatever stops us is carried on with next time.
    let mut line = ring(most / 2)?;
    let said = hear(&mut line)?;
    let asked = notes::send(home, &talk, &mut line, &said, false);
    let line = asked.is_ok().then_some(line);
    let sent = send(&talk, line, &|| ring(most / 2), &said, went);
    let again = || {
        let mut call = ring(most)?;
        hear(&mut call)?;
        Ok(call)
    };
    let fetched = fetch(&talk, &again, &said, start + most, went);
    match worst([asked, sent, fetched]) {
        Ok(()) => Ok(true),
        Err(e) if e.is::<No>() => Err(e),
        Err(e) => {
            eprintln!("ferry: a community isn't all swapped yet: {e}");
            Ok(false)
        }
    }
}
/// What went wrong, if anything did. Being told it's over matters more than a broken line.
pub(super) fn worst(all: impl IntoIterator<Item = R<()>>) -> R<()> {
    let mut wrong: Vec<_> = all.into_iter().filter_map(Result::err).collect();
    wrong.sort_by_key(|e| !e.is::<No>());
    wrong.into_iter().next().map_or(Ok(()), Err)
}
/// Does this with each of them. One that breaks the line gets the next one a new line, so it never stops the rest.
fn each<T>(
    mut line: Option<Call>,
    ring: &dyn Fn() -> R<Call>,
    some: impl IntoIterator<Item = T>,
    mut how: impl FnMut(&mut Call, T) -> R<()>,
) -> R<()> {
    let mut whole = Ok(());
    for one in some {
        let mut call = line.take().map_or_else(ring, Ok)?;
        match how(&mut call, one) {
            Ok(()) => line = Some(call),
            Err(e) => whole = Err(e),
        }
    }
    whole
}
pub(super) fn ids(said: &Value, of: &str, most: usize) -> Vec<Print> {
    let all = said[of].as_array().into_iter().flatten();
    let mut seen = BTreeSet::new();
    all.filter_map(|id| Print::read(id.as_str()?)).filter(|id| seen.insert(*id)).take(most).collect()
}
/// The last thing they say was decided there. It's written down beside each message they refuse, so it's only ever an id.
pub(super) fn latest(said: &Value) -> &str {
    let last = said["decisions"].as_array().and_then(|all| all.last()?.as_str());
    last.filter(|id| Print::read(id).is_some()).unwrap_or("none")
}
/// What they have and we don't. It's checked as if a stranger sent it, because the host may not be honest.
fn fetch(talk: &Folder, ring: &dyn Fn() -> R<Call>, said: &Value, until: Instant, went: &mut Went) -> R<()> {
    let here: BTreeSet<_> = talk.decisions()?.into_iter().map(|(id, _)| id).collect();
    let some: Vec<_> = ids(said, "decisions", DECISIONS).into_iter().filter(|id| !here.contains(id)).collect();
    let mut decided = Ok(());
    // A few at a time, so each time gets further however slow they or we are. What came is kept even if the line broke. A
    // wrong one stops the ones after it, but what people said still comes.
    for some in some.chunks(AT_ONCE) {
        let mut new = vec![];
        let came = each(None, ring, some, |call, id| {
            let sent = call.get(Thing::Talk(Some(*id)), MOST)?.ok_or("a decision is missing")?;
            new.push(managed::open(&sent).ok_or("a decision is damaged")?.1.to_vec());
            Ok(())
        });
        decided = worst([came, talk.follow(&new, until.max(Instant::now() + LAST))]);
        if decided.is_err() {
            break;
        }
    }
    let mut kept = talk.kept()?;
    let room = ALL.saturating_sub(kept.all().filter(|(m, _)| kept.counts(m)).count());
    let missing: Vec<_> = ids(said, "messages", ALL).into_iter().filter(|id| !kept.has(*id)).take(room).collect();
    let mut not = 0;
    let all = each(None, ring, missing, |call, id| {
        let Some(sent) = call.get(Thing::Talk(Some(id)), MOST)? else { return Ok(()) };
        let new = talk.hear(&mut kept, id, &sent)?;
        (went.got, not) = (went.got + u64::from(new), not + u64::from(!new));
        Ok(())
    });
    went.hidden = Some(kept.hidden(talk.key()?.public()));
    // Said once, because a host can list as many as it likes.
    if not > 0 {
        eprintln!("ferry: {not} messages from a community weren't kept");
    }
    worst([decided, all])
}
/// What we said and they don't have, oldest first, so an answer never comes before what it's about. What they didn't keep
/// before goes last, and only now and then, so it never holds up the rest.
fn send(talk: &Folder, line: Option<Call>, ring: &dyn Fn() -> R<Call>, said: &Value, went: &mut Went) -> R<()> {
    let theirs: BTreeSet<_> = ids(said, "messages", usize::MAX).into_iter().collect();
    let last = latest(said);
    let (me, kept) = (talk.key()?.public(), talk.kept()?);
    let mine = || kept.all().filter(|(m, _)| m.by == me);
    let back: BTreeSet<_> = mine().filter(|(m, _)| m.retracts).filter_map(|(m, _)| m.answers).collect();
    let (mut ours, mut again) = (vec![], vec![]);
    let slow = |id| talk.refused(id, last).is_some_and(|(why, _)| why.0 == "slow");
    for (m, path) in mine() {
        // Taken back before they ever heard it, so they never hear either.
        let never = if m.retracts { m.answers.is_some_and(|of| !theirs.contains(&of)) } else { back.contains(&m.id) };
        let waits = !theirs.contains(&m.id) && !never;
        talk.waits(m.id, waits)?;
        match talk.refused(m.id, last).filter(|_| waits) {
            None if waits => ours.push((m.number, *m, path)),
            // These only have to wait their turn, so the oldest goes first.
            Some((_, true)) if slow(m.id) => ours.push((m.number, *m, path)),
            Some((_, true)) => again.push((m.number, *m, path)),
            _ => {}
        }
    }
    ours.sort_by_key(|(number, ..)| *number);
    again.sort_by_key(|(number, ..)| *number);
    ours.extend(again.into_iter().take(AGAIN));
    let mut stop: Option<Refused> = None;
    each(line, ring, ours, |call, (_, m, path)| {
        // Somebody may have taken it back since we started.
        if talk.taken_back(m.release, m.id) {
            return Ok(());
        }
        // Nothing more is heard for now, so there's no need to ask about each one.
        if let Some(why) = stop.as_ref().filter(|why| !m.retracts && (why.0 != "slow" || m.answers.is_none())) {
            return talk.refuse(m.id, why, last);
        }
        let answer = call.give(Thing::Talk(Some(m.id)), &Folder::wrapped(path)?)?;
        if answer["kept"] == true {
            talk.waits(m.id, false)?;
            went.sent += 1;
            return Ok(());
        }
        // One they turn away never holds up the next.
        let why = Refused::read(answer["no"].as_str().unwrap_or(""));
        talk.refuse(m.id, &why, last)?;
        stop = Some(why).filter(Refused::stops).or(stop.take());
        Ok(())
    })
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
/// The ones somebody else keeps. Unless it's all of them, one that ended waits its turn.
pub(super) fn theirs(home: &Path, all: bool) -> R<Vec<PublicKey>> {
    let waits = |row: &Value| {
        let lately = row["tried"].as_u64().is_some_and(|tried| now().abs_diff(tried) < SELDOM);
        word(row, "state") == "ended" && !row["removed"].is_object() && lately
    };
    let all = rows(home)?.into_iter().filter(|row| row["mine"] != true && (all || !waits(row)));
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
