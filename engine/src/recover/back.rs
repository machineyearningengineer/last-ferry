//! The other end of a recovery code: a device that may never have seen any of it.
use super::{
    Asked, Code, Folder, Made, Ours, Path, PublicKey, R, SecretKey, Shelf, State, Value, devices, disk, fs, group,
    invite, json, link, named, ours, secret_now, spare, sure::signed, whoami,
};
use crate::action::Answer;

/// It's all opened and checked before anything changes, and
/// doing it again goes on where it stopped.
pub(super) fn back(a: &Asked, shelf: &Shelf, mut state: State, code: &Code) -> R<Answer> {
    let at =
        a.text("at").filter(|at| !at.is_empty()).ok_or("Say which folder your devices leave notes in, with --at")?;
    let at = fs::canonicalize(at).map_err(|e| format!("I can't find {at}: {e}"))?;
    let (home, lock) = (a.home, code.lock()?);
    let copy = lock.open(&at)?;
    let (secret, key, mine) = (copy.ours(), copy.key(), disk::key(home)?);
    let (ours, signs) = (Ours::from(&secret)?, SecretKey::read(&key).ok_or("The copy for that code is damaged")?);
    if mine.public() == signs.public() && mine.lock() > signs.lock() {
        return Err(
            "This device already has a newer key for that name, so that code is an old one. Nothing changed".into()
        );
    }
    let (me, here) = (whoami::device(home)?, secret_now(home));
    let others: Vec<_> = shelf.devices()?.into_iter().filter(|(id, _)| *id != me).map(|(_, name)| name).collect();
    let leaves = !here.is_empty() && here != secret;
    if leaves && !others.is_empty() && !a.yes("again") {
        let text =
            format!("Nothing changed. This device is paired with {}. To leave them, add --again", others.join(", "));
        return Ok(Answer { well: false, ..Answer::new(json!({ "back": false, "others": others }), text) });
    }
    if leaves {
        devices::part(shelf, home)?;
        shelf.set("notes", "")?;
    }
    ours::join(home, &secret)?;
    disk::keep(home, &key)?;
    if home.join("spare").exists() && spare::here(home, &key).is_none() {
        fs::rename(home.join("spare"), disk::free_name(home, "spare-old"))?;
    }
    state.drop_next();
    let left = copy.spare().is_some() && !copy.checked;
    let made = Made {
        id: lock.id,
        at: at.clone(),
        made: copy.made,
        spare: copy.spare().is_some(),
        left,
        ours: group(&secret),
        key: named(&signs),
    };
    state.now = Some(made);
    state.late = Some(at.clone());
    state.save(home)?;
    signed(shelf, home)?;
    let heard = if ours.left_in(&at) { reading(shelf, home, &ours, &at, signs.public()) } else { Err(LATE.into()) };
    if heard.is_ok() {
        state.late = None;
        state.save(home)?;
    }
    let mut text = match &heard {
        Ok(heard) => format!("You're {} again. {heard} things you did came back", signs.public()),
        Err(why) => format!(
            "You're {} again, but what you've read isn't here yet: {why}. Do the same again to go on",
            signs.public()
        ),
    };
    text += ". Your comics come back from your other devices, or from wherever you kept the files. Invitations and other apps' \
             passwords don't, so make new ones";
    text += ". If the device was stolen, shut it out with `ferry recovery --make --stolen --code FOLDER`";
    if left {
        text += ". You never typed this code back on it, so it may still have your spare code";
    }
    if devices::door(shelf)?.is_some() {
        text += ". Stop `ferry share` and start it again, so it uses what's new";
    }
    let (why, heard): (Option<String>, Value) = match heard {
        Ok(heard) => (None, heard.into()),
        Err(why) => (Some(why.to_string()), Value::Null),
    };
    let data = json!({
        "back": true, "name": signs.public().to_string(), "heard": heard, "why": why, "left": left,
        "invited": invite::any(shelf, home)?, "others": [],
    });
    Ok(Answer { well: why.is_none(), ..Answer::new(data, text) })
}
const LATE: &str = "your devices' notes haven't arrived in that folder";

/// What you've read, out of the folder. Only once it's there: writing our own first could hide it.
fn reading(shelf: &Shelf, home: &Path, ours: &Ours, at: &Path, name: PublicKey) -> R<usize> {
    let mut folder = Folder::new(at.into());
    let heard = ours.swap(shelf, &mut folder)?;
    shelf.set("notes", &at.display().to_string())?;
    let me = devices::here(shelf, home)?;
    // The device that's gone had this name. Nobody should go looking for it, or take this one for a copy of it.
    for (id, _) in shelf.devices()?.into_iter().filter(|(id, _)| *id != me) {
        let door = shelf.said_of(id.as_bytes(), "ferry")?;
        if door.and_then(|door| link(&door).ok()).is_some_and(|door| door.by == name) {
            shelf.say(id.as_bytes(), "ferry", "")?;
            shelf.say(id.as_bytes(), "name", "")?;
        }
    }
    devices::settle(shelf, home)?;
    ours.swap(shelf, &mut folder)?;
    Ok(heard)
}
/// Goes on once the notes are there.
pub(super) fn arrived(state: &mut State, shelf: &Shelf, home: &Path) -> R<()> {
    let (Some(at), Some(ours)) = (&state.late, ours::ours(home)?) else { return Ok(()) };
    // Paired with somebody else since, so nobody's waiting any more.
    let moved = state.now.as_ref().is_none_or(|made| made.ours != ours.name().to_string());
    if !moved && ours.left_in(at) {
        reading(shelf, home, &ours, at, disk::key(home)?.public())?;
        shelf.tick()?;
    } else if !moved {
        return Ok(());
    }
    state.late = None;
    state.save(home)
}
/// Keeps the folder your devices leave notes in. One we're still waiting for isn't written to, or a cloud drive could take our
/// empty notes for newer ones than yours.
pub(crate) fn follow(shelf: &Shelf, home: &Path, folder: &str) -> R<()> {
    let at = if folder.is_empty() { String::new() } else { fs::canonicalize(folder)?.display().to_string() };
    ours::secret(home, false)?;
    let _turn = disk::turn(home, super::FILE)?;
    // A damaged one is for `ferry recovery` to talk about, not for every sync.
    let mut state = State::load(home).unwrap_or_default();
    if state.late.as_ref().is_some_and(|late| late.display().to_string() == at) {
        return Ok(());
    }
    if state.late.take().is_some() {
        state.save(home)?;
    }
    shelf.set("notes", &at)
}
