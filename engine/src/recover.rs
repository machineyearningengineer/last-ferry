//! Everything back after losing a device, from a code on paper. The code opens one closed copy, in the folder your devices
//! leave notes in. What you've read is in those notes already, so the copy only holds what opens them and who you are.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, now, unhex},
    community,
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
use sure::{catch_up, check};

pub(crate) const RECOVERY: Action = Action {
    name: "recovery",
    says: "Get everything back after losing a device, from a code you wrote down. On its own, say whether yours works",
    needs: &[
        may("make", Kind::Yes, "Make a new code. It counts once you've typed it back with --code"),
        may("code", Kind::Secret, "Ask for a code. On its own, this checks it"),
        may("stolen", Kind::Yes, "With --make, also shut out a device you no longer have"),
        may(
            "lost",
            Kind::Yes,
            "With --make, go on without the old code. On its own, go on without what you've read, if it never arrives",
        ),
        may("back", Kind::Yes, "Get everything back on this device, with --at and --code"),
        may("at", Kind::Text, "With --back, the folder your devices leave notes in"),
        may("again", Kind::Yes, "With --back, leave the devices this one is paired with, or the name it has"),
    ],
    does: Does::Keys,
    run: recovery,
};
const FILE: &str = "recovery";
/// Each device shares under a name of its own, and this one can only replace the key of the name it has.
const OWN_NAME: &str = "The stolen device can still share under its own name. If it had a recovery code of its own, get that \
    name here once this is done, with `ferry recovery --back --again --at DIR --code FOLDER`. Then shut it out again with `ferry \
    recovery --make --stolen --code FOLDER`";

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
        Some(at) => Some(back::missing(home, at)),
        None => state.live().map(|made| old(made, shelf, home)).transpose()?.flatten().map(String::from),
    };
    let (is, mut text) = match (state.live(), &why) {
        (None, _) => ("none", "You have no recovery code. Make one with `ferry recovery --make FOLDER`".to_string()),
        (_, Some(why)) if state.late.is_some() => (
            "late",
            format!(
                "You have your name back, but {why}. It comes by itself once it's there. If it never will, go on without it \
                 with `ferry recovery --lost FOLDER`"
            ),
        ),
        // Only the code can open it, so nobody can say more than that.
        (_, None) => (
            "works",
            "Your recovery code's copy is in the folder. Check what you wrote down with `ferry recovery --code FOLDER`"
                .into(),
        ),
        (_, Some(why)) => ("old", format!("{why}. Make a new code with `ferry recovery --make FOLDER`")),
    };
    text += &older(state);
    let data = json!({
        "state": is, "why": why, "days": state.live().map(|made| now().saturating_sub(made.made) / 86400),
        "waiting": state.waiting().is_some(), "pending": state.next.as_ref().is_some_and(|next| next.sure),
        "asks": asks(state, home)?, "at": notes(shelf)?, "older": olds(state),
        "others": others(shelf, home)?, "invited": invite::anybody(home)?, "hosts": community::hosting(home)?,
    });
    Ok(Answer { well: why.is_none(), ..Answer::new(data, text) })
}
/// Where a copy an older code opens may still be.
fn olds(state: &State) -> Vec<&Path> {
    state.older.iter().map(|(at, _)| at.as_path()).collect()
}
/// Says so while there is one.
fn older(state: &State) -> String {
    state.older.first().map_or(String::new(), |(at, _)| {
        format!(
            ". An older code may still work, because Ferry can't take its copy out of {} now. It tries again each time you \
             sync. If that folder is gone for good, so is the copy",
            at.display()
        )
    })
}
/// What your other devices are called.
fn others(shelf: &Shelf, home: &Path) -> R<Vec<String>> {
    let me = whoami::device(home)?;
    Ok(shelf.devices()?.into_iter().filter(|(id, _)| *id != me).map(|(_, name)| name).collect())
}
/// Whether a new code needs the old one, because only its copy has the spare code.
fn asks(state: &State, home: &Path) -> R<bool> {
    let key = disk::key(home)?;
    let same = |made: &Made| made.spare && made.key.starts_with(&key.public().to_string());
    Ok(state.live().is_some_and(same) && spare::here(home, &fs::read(home.join("key"))?).is_none())
}
/// Whether the spare code for your name is in the copy your recovery code opens.
pub(crate) fn has_spare(home: &Path) -> bool {
    State::load(home).and_then(|state| asks(&state, home)).unwrap_or(false)
}
/// Says so, when what somebody just did left their code behind.
pub(crate) fn after(a: &Asked, mut answer: Answer) -> Answer {
    let state = State::load(a.home).unwrap_or_default();
    if state.live().is_some_and(|made| made.ours != group(&secret_now(a.home))) {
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
    let stuck = catch_up(&mut state, &shelf, a.home);
    let (make_one, back_again, lost) = (a.yes("make"), a.yes("back"), a.yes("lost"));
    if let (Err(why), true, true) = (&stuck, make_one || back_again, state.next.as_ref().is_some_and(|next| next.sure))
    {
        return Err(format!("Your last code isn't finished yet: {why}").into());
    }
    let without = lost && !make_one && !back_again && code.is_none() && !a.yes("stolen");
    if (a.yes("stolen") || lost) && !make_one && !without || make_one && back_again {
        return Err("Use --stolen with --make, --lost with --make or on its own, and --make or --back, not both".into());
    }
    match code.transpose()? {
        _ if without => back::without(&mut state, &shelf, a.home),
        code if make_one => make(a, &shelf, &mut state, code.as_ref()),
        Some(code) if back_again => back::back(a, &shelf, state, &code),
        None if back_again => Err("Add --code to type your recovery code".into()),
        Some(code) => check(&shelf, a.home, &mut state, &code),
        None => status(&state, &shelf, a.home),
    }
}

/// The spare code, from this device or from the copy the last code opens.
fn spare_for(a: &Asked, state: &State, key: &[u8], code: Option<&Code>) -> R<Option<Spare>> {
    if let Some(kept) = spare::here(a.home, key) {
        return Ok(Some(kept));
    }
    if let (Some(code), Some(made)) = (code, state.live()) {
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
    if state.late.is_some() {
        return Err("What you've read hasn't arrived yet, so a new code would lead to less than the one you have. Wait for it, \
                    or go on without it with `ferry recovery --lost FOLDER`"
            .into());
    }
    let at = notes(shelf)?.ok_or(
        "First choose a folder that will still be there without this device, such as one in a cloud drive or on a disk you \
         keep: `ferry sync --folder DIR FOLDER`",
    )?;
    let (home, stolen) = (a.home, a.yes("stolen"));
    if !at.is_dir() {
        return Err(format!(
            "The folder your devices leave notes in isn't here: {}. Nothing changed. Connect its disk or sign in to its \
             cloud drive, or choose another with `ferry sync --folder DIR FOLDER`",
            at.display()
        )
        .into());
    }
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
    let left = state.live().is_some_and(|made| made.left && made.key.starts_with(&signs.public().to_string()));
    let made =
        Made { id: lock.id.clone(), at, made: now(), spare: spare.is_some(), left, ours: group(&secret), key: name };
    let copy = Copy::new(&secret, &new, spare, made.made);
    state.drop_next();
    // Written here first, so a copy that nobody has the code for can always be found and taken away.
    state.next = Some(Next { ours: (was.0, hex(&secret)), key: (was.1, hex(&new)), sure: false, made });
    state.save(home)?;
    let at = notes(shelf)?.ok_or("couldn't make a code")?;
    if let Err(why) = lock.close(&at, &copy) {
        state.drop_next();
        state.save(home)?;
        return Err(why);
    }
    let made = &state.next.as_ref().ok_or("couldn't make a code")?.made;
    let mut text = format!(
        "Write this down, and keep it away from your devices:\n\n  {}\n\nWhoever has it and the folder {} can be you. Ferry \
         doesn't keep it, and won't show it again.\n\nThen type it back with `ferry recovery --code FOLDER`. {}",
        code.write(),
        made.at.display(),
        if stolen { "Nobody is shut out until you do" } else { "It counts from then on" }
    );
    if stolen && !others(shelf, home)?.is_empty() {
        text += "\n\n";
        text += OWN_NAME;
    }
    Ok(Answer::new(json!({ "code": code.write(), "at": made.at, "stolen": stolen, "spare": made.spare }), text))
}
