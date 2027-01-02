//! What a member hears from the Ferry that keeps their community. Everything they send is somebody else's word.
use super::{find, key, members};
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

/// Who a member showed they are on this line, and where the messages they were told about are.
#[derive(Default)]
pub(crate) struct Seat {
    /// The invitation they showed. With another one, nothing from before counts.
    way: Option<Print>,
    by: Option<PublicKey>,
    files: HashMap<Print, PathBuf>,
    /// The last decision here when we looked.
    seen: Option<Option<String>>,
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
        return Ok(which.is_none().then(|| json!({ "ended": true }).to_string().into()));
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
            json!({ "in": no.is_none(), "no": no }).to_string().into()
        }
        (None, None, _) => about(home, community, line, &row, by, seat)?.to_string().into(),
        (Some(id), Some(raw), Some(by)) => {
            let kept = take(home, community, way, by, id, &raw);
            let no = kept.inspect_err(|e| eprintln!("ferry: a community message wasn't kept: {e}")).err();
            let why = no.as_ref().and_then(|e| e.downcast_ref::<Refused>()).map(|why| why.0);
            json!({ "kept": no.is_none(), "no": why }).to_string().into()
        }
        (Some(id), None, Some(_)) => match seat.files.get(&id) {
            // One that can't be read never ends the line for the rest.
            Some(path) => match Folder::wrapped(path) {
                Ok(sent) => sent,
                Err(_) => return Ok(None),
            },
            None => return Ok(None),
        },
        (Some(_), _, None) => return Ok(None),
    };
    Ok(Some(said))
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
            row["ended"] = json!(true);
            Ok(())
        })?;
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
    let message = Message::read(raw, community).ok_or(Refused("wrong"))?;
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
