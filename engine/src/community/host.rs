//! What a member hears from the Ferry that keeps their community. Everything they send is somebody else's word.
use super::{find, is, key, members, word};
use crate::{
    R,
    discussion::{
        Folder,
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

/// What one member gets to send in all. Taking something back is always allowed for everything they could have said.
const EACH: u64 = 4096;

/// Who a member showed they are on this line, and where the messages they were told about are.
#[derive(Default)]
pub(crate) struct Seat {
    by: Option<PublicKey>,
    files: HashMap<Print, PathBuf>,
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
    let Some(row) = members::one(home, way.key())? else { return Ok(None) };
    if !members::live(&row) {
        return Ok(which.is_none().then(|| json!({ "ended": true }).to_string().into()));
    }
    let community = key(&row, "community").ok_or("The list of members is damaged")?;
    // Looked up again for each question, so it's always the writer this invitation belongs to now.
    let by = seat.by.filter(|by| key(&row, "by") == Some(*by));
    let said = match (which, sent, by) {
        (None, Some(raw), _) => {
            let no = claim(home, community, way, line, &raw, seat)?;
            json!({ "in": no.is_none(), "no": no }).to_string().into()
        }
        (None, None, _) => about(home, community, line, &row, by, seat)?.to_string().into(),
        (Some(id), Some(raw), Some(by)) => {
            let kept = take(home, community, way, by, id, &raw);
            let kept = kept.inspect_err(|e| eprintln!("ferry: a community message wasn't kept: {e}")).is_ok();
            json!({ "kept": kept }).to_string().into()
        }
        (Some(id), None, Some(_)) => match seat.files.get(&id) {
            Some(path) => Folder::wrapped(path)?,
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
    if said.line != line || said.by == community {
        return Ok(Some("used"));
    }
    let talk = Folder::managed(home, community)?;
    let no = members::with(home, way.key(), |row| {
        Ok(match key(row, "by") {
            Some(by) if by != said.by => Some("used"),
            Some(_) => None,
            None if talk.banned(said.by)? => Some("removed"),
            None => {
                row["by"] = json!(said.by.to_string());
                None
            }
        })
    })?;
    let no = no.unwrap_or(Some("used"));
    seat.by = no.is_none().then_some(said.by);
    Ok(no)
}
/// Before they've shown who they are, a link that nobody has used only says what it's for.
fn about(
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
        let (decisions, messages) = (talk.decisions()?, talk.messages()?);
        said["decisions"] = decisions.iter().map(|(id, _)| json!(id)).collect();
        said["messages"] = messages.keys().map(|id| json!(id)).collect();
        said["members"] = json!(joined(home, community)?);
        seat.files = decisions.into_iter().chain(messages).collect();
    }
    Ok(said)
}
pub(super) fn joined(home: &Path, community: PublicKey) -> R<usize> {
    Ok(members::of(home, community)?.iter().filter(|row| is(row, community) && key(row, "by").is_some()).count())
}
/// Keeps one message, if it's theirs, for this community, and called what it says.
fn take(home: &Path, community: PublicKey, way: &Way, by: PublicKey, id: Print, sent: &[u8]) -> R<()> {
    let (hint, raw) = managed::open(sent).ok_or("it isn't a message")?;
    let message = Message::read(raw, community).ok_or("it isn't signed for this community")?;
    if message.by != by || message.id != id {
        return Err("it's from somebody else".into());
    }
    let talk = Folder::managed(home, community)?;
    // Under the same lock that ends an invitation, so nothing arrives once somebody has been removed.
    let kept = members::with(home, way.key(), |row| {
        if key(row, "by") != Some(by) {
            return Err("the invitation is somebody else's".into());
        }
        if talk.messages()?.contains_key(&id) {
            return Ok(());
        }
        let count = row["count"].as_u64().unwrap_or(0);
        if count >= if message.retracts { 2 * EACH } else { EACH } {
            return Err(format!("{} has sent as much as one member can", word(row, "name")).into());
        }
        if !message.retracts {
            talk.hears(by)?;
        }
        talk.keep(&message, &hint, raw)?;
        row["count"] = json!(count + 1);
        Ok(())
    })?;
    kept.ok_or_else(|| "the invitation has ended".into())
}

impl Folder {
    fn proof(&self, line: Print) -> R<Vec<u8>> {
        tls::prove(line, &self.key()?)
    }
}
