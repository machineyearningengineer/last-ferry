//! The other end of a recovery code: a device that may never have seen any of it.
use super::{
    Asked, Code, Folder, Made, Ours, Path, PublicKey, R, SecretKey, Shelf, State, Value, devices, disk, fs, group,
    invite, json, kept, link, named, notes, others, ours, secret_now, spare, sure::signed,
};
use crate::{action::Answer, ours::Left};
use ferry_core::Fault;

/// It's all opened and checked before anything changes, and doing it again goes on where it stopped.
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
    let (here, others) = (secret_now(home), others(shelf, home)?);
    // What your devices shared before you shut one out. Its copy still has your name, but joining it again would be letting
    // that device back in.
    let was = group(&secret);
    if kept::is_shut(&at, &secret)? && !state.shut.contains(&was) {
        state.shut.push(was.clone());
    }
    let shut = state.shut.contains(&was);
    if shut && state.late.is_some() {
        return Err(
            "What you've read hasn't arrived yet. Wait for it, or go on without it with `ferry recovery --lost \
                    FOLDER`, and then do this again"
                .into(),
        );
    }
    let leaves = !shut && !here.is_empty() && here != secret;
    // Going on after something stopped us isn't a new question.
    let begun = state.live().is_some_and(|made| made.id == lock.id);
    let replaces =
        !begun && mine.public() != signs.public() && is_somebody(shelf, home, &state, shut || here == secret)?;
    let leaving = leaves && !others.is_empty();
    if (leaving || replaces) && !a.yes("again") {
        let mut text = "Nothing changed".to_string();
        if leaving {
            text += &format!(". This device is paired with {}, and would leave them", others.join(", "));
        }
        if replaces {
            text += &format!(
                ". This device is {} to others, and would be {} instead. Two devices can't both use a name, so only do this \
                 if the one that had it is gone",
                mine.public(),
                signs.public()
            );
        }
        text += ". To go on, add --again";
        let others = if leaving { others } else { vec![] };
        let data = json!({ "back": false, "others": others, "replaces": replaces });
        return Ok(Answer { well: false, ..Answer::new(data, text) });
    }
    // A device that has all of it already can write to the folder, whatever is in there.
    let member = here == secret && state.late.is_none() && notes(shelf)?.as_ref() == Some(&at);
    let other = !begun && state.live().is_some_and(|made| !made.key.starts_with(&signs.public().to_string()));
    state.drop_next();
    let left = copy.spare().is_some() && !copy.checked;
    // It isn't an older one any more, if it was.
    state.older.retain(|(_, id)| *id != lock.id);
    state.now = Some(Made {
        id: lock.id,
        at: at.clone(),
        made: copy.made,
        spare: copy.spare().is_some(),
        left,
        ours: group(&secret),
        key: named(&signs),
    });
    if !shut {
        state.late = (!member).then(|| at.clone());
    }
    // Written down before anything else, so wherever we're stopped, a folder whose notes didn't arrive isn't written to.
    state.save(home)?;
    if !shut && !member {
        if leaves {
            devices::part(shelf, home)?;
        }
        shelf.set("notes", "")?;
        ours::join(home, &secret)?;
    }
    disk::keep(home, &key)?;
    if home.join("spare").exists() && spare::here(home, &key).is_none() {
        fs::rename(home.join("spare"), disk::free_name(home, "spare-old"))?;
    }
    signed(shelf, home)?;
    let heard = if shut {
        Ok(0)
    } else if member || matches!(ours.left_in(&at), Ok(Left::Notice)) {
        reading(shelf, home, &ours, &at, signs.public())
    } else {
        Err(missing(home, &at).into())
    };
    if heard.is_ok() && !shut {
        state.late = None;
        state.save(home)?;
    }
    let mut text = match &heard {
        Ok(_) if shut => format!(
            "You're {} now. Only the name came back, because one of the devices it shared with was shut out. Pair this one with \
             those you still have, with `ferry pair FOLDER`",
            signs.public()
        ),
        Ok(heard) => format!("You're {} again. {heard} things you did came back", signs.public()),
        Err(why) => format!(
            "You're {} again, but what you've read isn't here yet: {why}. It comes by itself once it's there. If it never \
             will, go on without it with `ferry recovery --lost FOLDER`",
            signs.public()
        ),
    };
    if !shut {
        text += ". Your comics come back from your other devices, or from wherever you kept the files. Invitations and other \
                 apps' passwords don't, so make new ones";
    }
    if other {
        text += ". The recovery code you had here is still good for this device's old name, so keep it if you want that back";
    }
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
        "invited": invite::any(shelf, home)?, "others": [], "replaces": false, "shut": shut,
    });
    Ok(Answer { well: why.is_none(), ..Answer::new(data, text) })
}
/// Whether this device is somebody to others, or to you: then being somebody else is a question, not a detail. That a shelf is
/// signed says nothing, because the app signs every one.
fn is_somebody(shelf: &Shelf, home: &Path, state: &State, together: bool) -> R<bool> {
    let paired = together && !others(shelf, home)?.is_empty();
    Ok(paired || state.live().is_some() || invite::anybody(home)? || invite::is_public(shelf)?)
}
/// What we're waiting for, in words that go after "but".
pub(super) fn missing(home: &Path, at: &Path) -> String {
    match ours::ours(home).and_then(|ours| ours.map(|ours| ours.left_in(at)).transpose()) {
        Ok(Some(Left::Notice)) => "part of what you've read hasn't arrived in that folder".into(),
        Ok(Some(Left::Damaged)) => {
            "the file that leads to what you've read is damaged in that folder, or only part of it has arrived".into()
        }
        Ok(_) => "your devices' notes haven't arrived in that folder".into(),
        Err(e) => e.to_string(),
    }
}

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
    if !moved {
        if !matches!(ours.left_in(at), Ok(Left::Notice)) {
            return Ok(());
        }
        signed(shelf, home)?;
        reading(shelf, home, &ours, at, disk::key(home)?.public())?;
        shelf.tick()?;
    }
    state.late = None;
    state.save(home)
}
/// Goes on without what never arrived, because you said so. What's in the folder is moved aside and never thrown away, and
/// only if it's sure that it can't be read.
pub(super) fn without(state: &mut State, shelf: &Shelf, home: &Path) -> R<Answer> {
    if state.late.is_none() {
        return Err("Nothing is missing. To make a new code without the old one, use --make --lost".into());
    }
    let came = arrived(state, shelf, home);
    let (Some(at), Some(ours)) = (state.late.clone(), ours::ours(home)?) else {
        return Ok(Answer::new(
            json!({ "back": true, "came": true }),
            "It did arrive, so nothing was lost".to_string(),
        ));
    };
    if let Err(e) = came
        && matches!(e.downcast_ref(), Some(Fault::Newer))
    {
        return Err(e);
    }
    ours.left_in(&at)?;
    ours.set_aside(&at)?;
    signed(shelf, home)?;
    reading(shelf, home, &ours, &at, disk::key(home)?.public())?;
    state.late = None;
    state.save(home)?;
    let text = "You've gone on without it. This device starts with what it knows, and your other devices add what they have when \
                they sync. What was in the folder is set aside there";
    Ok(Answer::new(json!({ "back": true, "came": false }), text.to_string()))
}
/// Keeps the folder your devices leave notes in. One we're still waiting for isn't written to, or a cloud drive could take our
/// empty notes for newer ones than yours.
pub(crate) fn follow(shelf: &Shelf, home: &Path, folder: &str) -> R<()> {
    let at = match folder {
        "" => String::new(),
        _ => fs::canonicalize(folder).map_err(|e| format!("I can't find {folder}: {e}"))?.display().to_string(),
    };
    ours::secret(home, false)?;
    let _turn = disk::turn(home, super::FILE)?;
    // A damaged one is for `ferry recovery` to talk about, not for every sync.
    let mut state = State::load(home).unwrap_or_default();
    if state.late.as_ref().is_some_and(|late| late.display().to_string() == at) {
        return Ok(());
    }
    if state.late.is_some() {
        // The folder moved, and what we wait for may have moved with it.
        let new = Path::new(&at);
        let here = state.now.as_ref().is_some_and(|made| kept::there(new, &made.id));
        let left = ours::ours(home)?.map(|ours| ours.left_in(new)).transpose();
        let waits = !at.is_empty() && (here || !matches!(left, Ok(None | Some(Left::Nothing))));
        if let (true, Some(made)) = (here, &mut state.now) {
            made.at = new.into();
        }
        state.late = waits.then(|| new.into());
        state.save(home)?;
        if waits {
            return Ok(());
        }
    }
    shelf.set("notes", &at)
}
