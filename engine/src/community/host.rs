//! What a member hears from the Ferry that keeps their community. Everything they send is somebody else's word.
use super::{find, key, members, notes, pace};
use crate::{
    R,
    answers::now,
    discussion::{
        Folder, Refused,
        managed::{self, MOST, Message},
    },
    tls,
    way::Way,
};
use ferry_core::{
    Fault, Print, PublicKey, format,
    http::{Request, Thing},
    list,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

/// How long it can take to write down that somebody was removed.
const SOON: u64 = 60;

/// Who a member showed they are on this line, and where the messages they were told about are.
#[derive(Default)]
pub(crate) struct Seat {
    /// The invitation they showed. With another one, nothing from before counts.
    way: Option<Print>,
    by: Option<PublicKey>,
    files: HashMap<Print, PathBuf>,
    /// The last decision here when we looked.
    seen: Option<Option<String>>,
    /// Somebody who was removed, once they've shown it's them. They can only appeal.
    gone: Option<PublicKey>,
}
impl Seat {
    /// Forgets what they were told about if they've been banned since. Only read again after another decision, because it
    /// takes a while.
    fn look(&mut self, home: &Path, community: PublicKey, by: PublicKey) -> R<()> {
        let talk = Folder::managed(home, community)?;
        let last = Some(talk.latest()?);
        if self.seen != last {
            if talk.banned(by)? {
                self.files.clear();
            }
            self.seen = last;
        }
        Ok(())
    }
}

/// An answer for a member. Nothing is a no. A fault is a no too, and ends the line, because what they sent may not have
/// been read.
pub(crate) fn answer(
    home: &Path,
    asked: &Request,
    way: &Way,
    line: Print,
    seat: &mut Seat,
    body: impl FnOnce(u64) -> R<Vec<u8>>,
) -> R<Option<Vec<u8>>> {
    let Some(Thing::Talk(which)) = asked.may(way.caller) else { return Ok(None) };
    if asked.gives.is_some_and(|size| size > MOST) {
        return Err(Fault::TooBig.into());
    }
    let sent = asked.gives.map(body).transpose()?;
    if seat.way != Some(way.key()) {
        *seat = Seat { way: Some(way.key()), ..Seat::default() };
    }
    let Some(row) = members::one(home, way.key())? else { return Ok(None) };
    if !members::live(&row) {
        return ended(home, &row, line, which, sent, seat);
    }
    let community = key(&row, "community").ok_or("The list of members is damaged")?;
    // Looked up again for each question, so it's always the writer this invitation belongs to now.
    let by = seat.by.filter(|by| key(&row, "by") == Some(*by));
    if let (Some(by), None) = (by, &sent) {
        seat.look(home, community, by)?;
    }
    let said = match (which, sent, by) {
        (None, Some(raw), _) => {
            let no = claim(home, community, way, line, &raw, seat)?;
            let mut said = json!({ "in": no.is_none(), "no": no });
            if let Some(by) = seat.gone {
                said["removed"] = notes::removed(home, community, by)?;
                said["settled"] = json!(notes::settled(home, community, by, true)?);
            }
            said.to_string().into()
        }
        (None, None, _) => about(home, community, line, &row, by, seat)?.to_string().into(),
        (Some(id), Some(raw), Some(by)) => kept(&take(home, community, way, by, id, &raw)),
        (Some(id), Some(raw), None) => match seat.gone {
            Some(by) => kept(&beg(home, community, by, id, &raw)),
            None => return Ok(None),
        },
        (Some(id), None, Some(_)) => match seat.files.get(&id) {
            // One that can't be read never ends the line for the rest.
            Some(path) => match Folder::wrapped(path) {
                Ok(sent) => sent,
                Err(_) => return Ok(None),
            },
            None => return Ok(None),
        },
        (Some(_), None, None) => return Ok(None),
    };
    Ok(Some(said))
}
fn kept(went: &R<()>) -> Vec<u8> {
    let no = went.as_ref().inspect_err(|e| eprintln!("ferry: a community message wasn't kept: {e}")).err();
    let why = no.and_then(|e| e.downcast_ref::<Refused>()).map(|why| why.0);
    json!({ "kept": no.is_none(), "no": why }).to_string().into()
}
/// Whether the whole community is over. Nobody was removed from that.
pub(super) fn over(home: &Path, community: PublicKey) -> R<bool> {
    Ok(find(home, community)?["ended"] == true)
}
/// What an invitation that ended still says. Only whoever used it hears that they were removed, and why, and they can ask
/// the host to think again.
fn ended(
    home: &Path,
    row: &Value,
    line: Print,
    which: Option<Print>,
    sent: Option<Vec<u8>>,
    seat: &mut Seat,
) -> R<Option<Vec<u8>>> {
    let community = key(row, "community").ok_or("The list of members is damaged")?;
    if let Some(id) = which {
        let (Some(by), Some(raw)) = (seat.gone, sent) else { return Ok(None) };
        return Ok(Some(kept(&beg(home, community, by, id, &raw))));
    }
    let mut said = json!({ "ended": true });
    let shown = sent.and_then(|raw| list::open_claimed::<format::Line>(&raw).ok()).filter(|said| said.line == line);
    let Some(by) = shown.map(|said| said.by).filter(|by| key(row, "by") == Some(*by)) else {
        return Ok(Some(said.to_string().into()));
    };
    let removed = notes::removed(home, community, by)?;
    if removed.is_object() {
        *seat = Seat { way: seat.way, gone: Some(by), ..Seat::default() };
        said["removed"] = removed;
        said["settled"] = json!(notes::settled(home, community, by, true)?);
    } else if row["out"].as_u64().is_some_and(|out| now().abs_diff(out) < SOON) && !over(home, community)? {
        // It's being written down just now, so they hear it next time.
        return Ok(None);
    }
    said["in"] = json!(false);
    Ok(Some(said.to_string().into()))
}
/// Keeps an appeal from somebody who was removed. Nothing else they send is kept, because a report needs a member.
fn beg(home: &Path, community: PublicKey, by: PublicKey, id: Print, sent: &[u8]) -> R<()> {
    let (_, raw) = managed::open(sent).ok_or(Refused("wrong"))?;
    notes::hear(home, community, by, id, raw)
}
/// The first writer to use an invitation is the only one it's for. They sign this line, so nobody can use a proof again.
fn claim(
    home: &Path,
    community: PublicKey,
    way: &Way,
    line: Print,
    raw: &[u8],
    seat: &mut Seat,
) -> R<Option<&'static str>> {
    let Ok(said) = list::open_claimed::<format::Line>(raw) else { return Ok(Some("used")) };
    *seat = Seat { way: Some(way.key()), ..Seat::default() };
    let row = members::one(home, way.key())?.unwrap_or_default();
    let by = key(&row, "by");
    if said.line != line || said.by == community || by.or(key(&row, "for")).is_some_and(|by| by != said.by) {
        return Ok(Some("used"));
    }
    let talk = Folder::managed(home, community)?;
    // Somebody who's in already still hears what was decided, so they know if they're let back. That's all they hear.
    if by.is_none() && talk.banned(said.by)? {
        seat.gone = Some(said.by);
        return Ok(Some("removed"));
    }
    let sat = members::with(home, way.key(), |row| {
        if key(row, "by").is_none() {
            (row["by"], row["since"]) = (json!(said.by.to_string()), json!(now()));
        }
        Ok(key(row, "by") == Some(said.by))
    })?;
    let no = if sat != Some(true) {
        Some("used")
    } else if by.is_none() && talk.banned(said.by)? {
        // They were removed while they sat down.
        members::with(home, way.key(), |row| {
            members::put_out(row);
            Ok(())
        })?;
        seat.gone = Some(said.by);
        Some("removed")
    } else {
        None
    };
    seat.by = no.is_none().then_some(said.by);
    Ok(no)
}
/// Before they've shown who they are, a link that nobody has used only says what it's for.
pub(super) fn about(
    home: &Path,
    community: PublicKey,
    line: Print,
    row: &Value,
    by: Option<PublicKey>,
    seat: &mut Seat,
) -> R<Value> {
    if by.is_none() && key(row, "by").is_some() {
        return Ok(json!({ "used": true }));
    }
    let here = find(home, community)?;
    let talk = Folder::managed(home, community)?;
    let mut said = json!({
        "community": community.to_string(), "name": here["name"], "about": here["about"],
        // Signed for this line by the community itself, so nobody else can say they keep it.
        "proof": String::from_utf8(talk.proof(line)?)?,
    });
    if by.is_some() {
        let (decisions, kept) = (talk.decisions()?, talk.kept()?);
        // What somebody was banned for stays here. Their own is always listed, so their Ferry knows it arrived.
        let theirs = by.map(|by| kept.aside_by(by)).unwrap_or_default();
        let alone = theirs.is_some();
        let some = kept.all().filter(|(m, _)| Some(m.by) == by || !alone && kept.counts(m));
        // Comments first, so what answers one never comes before it.
        let mut messages: Vec<_> = some.map(|(m, path)| (m.answers.is_some(), m.id, path.clone())).collect();
        messages.extend(theirs.into_iter().flatten().map(|(id, path)| (false, id, path)));
        messages.sort();
        said["decisions"] = decisions.iter().map(|(id, _)| json!(id)).collect();
        said["messages"] = messages.iter().map(|(_, id, _)| json!(id)).collect();
        if !alone {
            said["members"] = json!(joined(home, community)?);
        }
        said["settled"] = json!(by.map(|by| notes::settled(home, community, by, false)).transpose()?);
        let out = by.filter(|by| kept.policy().banned(*by));
        said["removed"] = json!(out.map(|by| notes::removed(home, community, by)).transpose()?);
        seat.files = decisions.into_iter().chain(messages.into_iter().map(|(_, id, path)| (id, path))).collect();
    }
    Ok(said)
}
pub(super) fn joined(home: &Path, community: PublicKey) -> R<usize> {
    Ok(members::writers(&members::of(home, community)?).len())
}
/// Keeps one message, if it's theirs, for this community, and called what it says.
fn take(home: &Path, community: PublicKey, way: &Way, by: PublicKey, id: Print, sent: &[u8]) -> R<()> {
    let (hint, raw) = managed::open(sent).ok_or(Refused("wrong"))?;
    let Some(message) = Message::read(raw, community) else { return notes::hear(home, community, by, id, raw) };
    if message.by != by || message.id != id {
        return Err(Refused("wrong").into());
    }
    let talk = Folder::managed(home, community)?;
    // One message at a time here, so two can't both take the last place. Other communities don't wait for it.
    let _turn = talk.turn()?;
    let kept = talk.kept()?;
    if kept.has(id) {
        return Ok(());
    }
    if !message.retracts {
        kept.hears(by)?;
    }
    kept.admits(&message, community)?;
    if message.answers.is_none() {
        pace::count(home, community, kept.policy(), by, now())?;
    }
    talk.note(message.release, id, &hint)?;
    // Under the lock that ends an invitation, so nothing arrives once somebody has been removed.
    let stored = members::during(home, way.key(), |row| match key(row, "by") == Some(by) {
        true => talk.store(&message, raw),
        false => Err("the invitation is somebody else's".into()),
    })?;
    stored.map(|_| ()).ok_or_else(|| "the invitation has ended".into())
}

impl Folder {
    fn proof(&self, line: Print) -> R<Vec<u8>> {
        tls::prove(line, &self.key()?)
    }
}
