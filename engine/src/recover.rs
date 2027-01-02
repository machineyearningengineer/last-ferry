//! Everything back after losing a device, from a code on paper. The code opens one closed copy, in the folder your devices
//! leave notes in. What you've read is in those notes already, so the copy only holds what opens them and who you are.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, now, unhex},
    copy::link,
    devices, disk, invite,
    ours::{self, Folder, Ours},
    shelf::Shelf,
    sign, spare, whoami,
};
use ferry_core::{PublicKey, SecretKey, key::Spare};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod back;
mod kept;
mod state;
mod sure;
pub(crate) use back::follow;
pub(crate) use kept::likely;
use kept::{Code, Copy};
use state::{Made, Next, State};
pub(crate) use sure::resume;
use sure::{check, finish};

pub(crate) const RECOVERY: Action = Action {
    name: "recovery",
    says: "Get everything back after losing a device, from a code you wrote down. On its own, say whether yours works",
    needs: &[
        may("make", Kind::Yes, "Make a new code. It counts once you've typed it back with --code"),
        may("code", Kind::Secret, "Ask for a code. On its own, this checks it"),
        may("stolen", Kind::Yes, "With --make, also shut out a device you no longer have"),
        may("lost", Kind::Yes, "With --make, go on without the old code"),
        may("back", Kind::Yes, "Get everything back on this device, with --at and --code"),
        may("at", Kind::Text, "With --back, the folder your devices leave notes in"),
        may("again", Kind::Yes, "With --back, leave the devices this one is paired with"),
    ],
    does: Does::Keys,
    run: recovery,
};
const FILE: &str = "recovery";

/// The name of what your devices share, which gives nothing away, or nothing if they don't.
fn group(secret: &[u8]) -> String {
    Ours::from(secret).map_or(String::new(), |ours| ours.name().to_string())
}
fn named(key: &SecretKey) -> String {
    format!("{} {}", key.public(), key.lock())
}
fn secret_now(home: &Path) -> Vec<u8> {
    fs::read(home.join("ours")).unwrap_or_default()
}
fn notes(shelf: &Shelf) -> R<Option<PathBuf>> {
    Ok(shelf.own("notes")?.filter(|at| !at.is_empty()).map(PathBuf::from))
}
/// Why the code wouldn't get back what's here now. Nothing, if it would.
fn old(made: &Made, shelf: &Shelf, home: &Path) -> R<Option<&'static str>> {
    let same = group(&secret_now(home)) == made.ours && named(&disk::key(home)?) == made.key;
    Ok(if !same {
        Some("Your devices or your key changed since you made it")
    } else if notes(shelf)?.as_ref() != Some(&made.at) {
        Some("Your devices leave their notes somewhere else now")
    } else if !made.at.is_dir() {
        Some("The folder with its copy isn't here now")
    } else if !kept::there(&made.at, &made.id) {
        Some("Its copy isn't in the folder any more")
    } else {
        None
    })
}
fn status(state: &State, shelf: &Shelf, home: &Path) -> R<Answer> {
    let why = match &state.late {
        Some(_) => Some("What you've read hasn't arrived in the folder yet"),
        None => state.now.as_ref().map(|made| old(made, shelf, home)).transpose()?.flatten(),
    };
    let (is, text) = match (&state.now, why) {
        (None, _) => ("none", "You have no recovery code. Make one with `ferry recovery --make FOLDER`".to_string()),
        _ if state.late.is_some() => {
            ("late", "You have your name back, but what you've read hasn't arrived in the folder yet".into())
        }
        (_, None) => {
            ("works", "Your recovery code works. Check what you wrote down with `ferry recovery --code FOLDER`".into())
        }
        (_, Some(why)) => ("old", format!("{why}. Make a new code with `ferry recovery --make FOLDER`")),
    };
    let data = json!({
        "state": is, "why": why, "days": state.now.as_ref().map(|made| now().saturating_sub(made.made) / 86400), "waiting": state.next.as_ref().is_some_and(|next| !next.sure),
        "pending": state.next.as_ref().is_some_and(|next| next.sure),
        "asks": asks(state, home)?, "at": notes(shelf)?,
    });
    Ok(Answer { well: why.is_none(), ..Answer::new(data, text) })
}
/// Whether a new code needs the old one, because only its copy has the spare code.
fn asks(state: &State, home: &Path) -> R<bool> {
    let key = disk::key(home)?;
    let same = |made: &Made| made.spare && made.key.starts_with(&key.public().to_string());
    Ok(state.now.as_ref().is_some_and(same) && spare::here(home, &fs::read(home.join("key"))?).is_none())
}
/// Says so, when what somebody just did left their code behind.
pub(crate) fn after(a: &Asked, mut answer: Answer) -> Answer {
    let made = State::load(a.home).ok().and_then(|state| state.now);
    if made.is_some_and(|made| made.ours != group(&secret_now(a.home))) {
        answer.text +=
            "\n\nYour recovery code is for how things were before. Make a new one with `ferry recovery --make FOLDER`";
    }
    answer
}

fn recovery(a: &Asked) -> R<Answer> {
    let (shelf, code) = (a.shelf()?, a.text("code").map(Code::read));
    disk::key(a.home)?;
    let _turn = disk::turn(a.home, FILE)?;
    let mut state = State::load(a.home)?;
    let (stuck, changes) = (finish(&mut state, &shelf, a.home), a.yes("make") || a.yes("back"));
    if let (Err(why), true) = (&stuck, changes) {
        return Err(format!("Your last code isn't finished yet: {why}").into());
    }
    if (a.yes("stolen") || a.yes("lost")) && !a.yes("make") || a.yes("make") && a.yes("back") {
        return Err("Use --stolen and --lost with --make, and --make or --back, not both".into());
    }
    match code.transpose()? {
        code if a.yes("make") => make(a, &shelf, &mut state, code.as_ref()),
        Some(code) if a.yes("back") => back::back(a, &shelf, state, &code),
        None if a.yes("back") => Err("Add --code to type your recovery code".into()),
        Some(code) => check(&shelf, a.home, &mut state, &code),
        None => status(&state, &shelf, a.home),
    }
}

/// The spare code, from this device or from the copy the last code opens.
fn spare_for(a: &Asked, state: &State, key: &[u8], code: Option<&Code>) -> R<Option<Spare>> {
    if let Some(kept) = spare::here(a.home, key) {
        return Ok(Some(kept));
    }
    if let (Some(code), Some(made)) = (code, &state.now) {
        let lock = code.lock()?;
        if lock.id != made.id {
            return Err("That's a recovery code, but not your latest one. Nothing changed".into());
        }
        let at = SecretKey::read(key).ok_or("The key file is damaged")?.lock();
        return Ok(lock.open(&made.at)?.spare().filter(|spare| SecretKey::cut(spare, at).as_deref() == Some(key)));
    }
    if asks(state, a.home)? && !a.yes("lost") {
        return Err("Only the copy your old code opens has your spare code. Add --code to type the old one. If you've lost it, \
                    add --lost: everything else still works, but a stolen key can't be replaced any more"
            .into());
    }
    Ok(None)
}
fn make(a: &Asked, shelf: &Shelf, state: &mut State, code: Option<&Code>) -> R<Answer> {
    let at = notes(shelf)?.ok_or(
        "First choose a folder that will still be there without this device, such as one in a cloud drive or on a disk you \
         keep: `ferry sync --folder DIR FOLDER`",
    )?;
    let (home, stolen) = (a.home, a.yes("stolen"));
    let (key, mut secret) = (fs::read(home.join("key"))?, ours::secret(home, false)?);
    let spare = spare_for(a, state, &key, code)?;
    // What the code leads to has to be there before the code is.
    devices::here(shelf, home)?;
    let swapped = Ours::from(&secret)?.swap(shelf, &mut Folder::new(at.clone()));
    if !stolen {
        swapped?;
    }
    let (was, mut new) = ((hex(&secret), hex(&key)), key.clone());
    if stolen {
        secret = vec![0; 32];
        getrandom::fill(&mut secret).map_err(|_| "couldn't make a secret")?;
        // Nobody can say whether that device had this key too. If it was this one's before, it did.
        let lock = SecretKey::read(&key).ok_or("The key file is damaged")?.lock();
        new = spare.and_then(|spare| SecretKey::cut(&spare, lock.checked_add(1)?)).unwrap_or(key);
    }
    let (code, signs) = (Code::fresh()?, SecretKey::read(&new).ok_or("The key file is damaged")?);
    let (lock, name) = (code.lock()?, named(&signs));
    let left = state.now.as_ref().is_some_and(|made| made.left && made.key.starts_with(&signs.public().to_string()));
    let made =
        Made { id: lock.id.clone(), at, made: now(), spare: spare.is_some(), left, ours: group(&secret), key: name };
    let copy = Copy::new(&secret, &new, spare, made.made);
    state.drop_next();
    // Written here first, so a copy that nobody has the code for can always be found and taken away.
    state.next = Some(Next { ours: (was.0, hex(&secret)), key: (was.1, hex(&new)), sure: false, made });
    state.save(home)?;
    let made = &state.next.as_ref().ok_or("couldn't make a code")?.made;
    lock.close(&made.at, &copy)?;
    let text = format!(
        "Write this down, and keep it away from your devices:\n\n  {}\n\nWhoever has it and the folder {} can be you. Ferry \
         doesn't keep it, and won't show it again.\n\nThen type it back with `ferry recovery --code FOLDER`. {}",
        code.write(),
        made.at.display(),
        if stolen { "Nobody is shut out until you do" } else { "It counts from then on" }
    );
    Ok(Answer::new(json!({ "code": code.write(), "at": made.at, "stolen": stolen, "spare": made.spare }), text))
}
