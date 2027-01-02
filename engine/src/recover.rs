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
pub(crate) use back::follow;
pub(crate) use kept::likely;
use kept::{Code, Copy};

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

/// What this device remembers about a code. Never the code, or anything that opens what it opens.
#[derive(Serialize, Deserialize, Clone)]
struct Made {
    id: String,
    /// The folder its copy is in.
    at: PathBuf,
    /// When, in seconds.
    made: u64,
    /// Whether the spare code is in the copy. Then it's nowhere else.
    spare: bool,
    /// Whether a device that's gone may still have the spare code too.
    left: bool,
    /// What the copy gets back, so it's known when that's no longer how things are.
    ours: String,
    key: String,
}
/// A code that was shown, but may not be written down yet. The one before it works until this is sure.
#[derive(Serialize, Deserialize)]
struct Next {
    made: Made,
    /// What to change once it's sure: what your devices share and the key, from and to. They're only different after a theft.
    ours: (String, String),
    key: (String, String),
    /// It was typed back. From here on it's finished, whatever stops us.
    sure: bool,
}
#[derive(Serialize, Deserialize, Default)]
struct State {
    now: Option<Made>,
    next: Option<Next>,
    /// The folder we got a name back from, until what you've read has arrived in it too.
    #[serde(default)]
    late: Option<PathBuf>,
}
impl State {
    fn load(home: &Path) -> R<State> {
        match fs::read(home.join(FILE)) {
            Ok(raw) => serde_json::from_slice(&raw).map_err(|_| {
                format!("What Ferry remembers about your recovery code is damaged. Check {}", home.join(FILE).display())
                    .into()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self, home: &Path) -> R<()> {
        disk::secret(&home.join(FILE), &serde_json::to_vec(self)?)
    }
    /// Drops a code nobody typed back.
    fn drop_next(&mut self) {
        if let Some(next) = self.next.take() {
            kept::forget(&next.made.at, &next.made.id);
        }
    }
}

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

/// Typing it back is what makes it count.
fn check(shelf: &Shelf, home: &Path, state: &mut State, code: &Code) -> R<Answer> {
    let lock = code.lock()?;
    if let Some(next) = state.next.as_mut().filter(|next| next.made.id == lock.id) {
        if hex(&secret_now(home)) != next.ours.0 || hex(&fs::read(home.join("key"))?) != next.key.0 {
            return Err("Your devices or your key changed since you made that code. Make another one".into());
        }
        let mut copy = lock.open(&next.made.at)?;
        copy.checked = true;
        lock.close(&next.made.at, &copy)?;
        let (stolen, moved) = (next.ours.0 != next.ours.1, next.key.0 != next.key.1);
        next.sure = true;
        state.save(home)?;
        let done = finish(state, shelf, home);
        let mut text = "That's right. This code works now, and any older one doesn't".to_string();
        if stolen {
            text += ". The device you don't have hears nothing new from your others. Pair each one you still have again with \
                     `ferry pair FOLDER`, because until then they still trust it. Change the password of the cloud drive too, \
                     if it was signed in there, and if another app on it reads this shelf, end that one with `ferry revoke`";
            text += if moved {
                ". You have a new key under the same name. Share once, so people hear about it"
            } else {
                ". Your key is the same, because the spare code isn't here. If that device had it, use `ferry restore --stolen`"
            };
        }
        let left = state.now.as_ref().is_some_and(|made| made.left);
        if stolen && left {
            text += ". That device may still have your spare code, so whoever has it could still be you. Start a new name if \
                     that matters";
        }
        if devices::door(shelf)?.is_some() {
            text += ". Stop `ferry share` and start it again, so it uses what's new";
        }
        if let Err(why) = &done {
            text += &format!(". The folder isn't up to date yet: {why}. It's finished the next time you sync");
        }
        let data = json!({ "state": "works", "stolen": stolen, "key": moved, "left": stolen && left, "pending": done.is_err() });
        let answer = Answer { well: done.is_ok(), ..Answer::new(data, text) };
        return Ok(if moved { spare::warn(answer, disk::key(home)?.lock()) } else { answer });
    }
    let Some(made) = state.now.as_ref().filter(|made| made.id == lock.id) else {
        return Err("That's a recovery code, but not your latest one. Nothing changed".into());
    };
    lock.open(&made.at)?;
    let mut answer = status(state, shelf, home)?;
    if answer.well {
        answer.text = "That's your code, and it works".into();
    }
    Ok(answer)
}
/// Goes on with what was started, if something stopped us. What can't be done now is tried again the next time.
pub(crate) fn resume(shelf: &Shelf, home: &Path) {
    if !home.join(FILE).exists() {
        return;
    }
    let done = disk::turn(home, FILE).and_then(|_turn| {
        let mut state = State::load(home)?;
        finish(&mut state, shelf, home)?;
        back::arrived(&mut state, shelf, home)
    });
    if let Err(e) = done {
        eprintln!("ferry: {e}");
    }
}
/// Everything that follows from a code that's sure. Each step can be done twice, and nothing is thrown away before the copy
/// that has it was read back.
fn finish(state: &mut State, shelf: &Shelf, home: &Path) -> R<()> {
    let Some(next) = state.next.as_ref().filter(|next| next.sure) else { return Ok(()) };
    let bytes = |text: &str| unhex(text).ok_or("What Ferry remembers about your recovery code is damaged");
    let (was, new) = (bytes(&next.ours.0)?, bytes(&next.ours.1)?);
    let stolen = was != new;
    if stolen && fs::read(home.join("key"))? == bytes(&next.key.0)? {
        disk::keep(home, &bytes(&next.key.1)?)?;
    }
    if stolen && secret_now(home) == was {
        devices::part(shelf, home)?;
        ours::join(home, &new)?;
    }
    if next.made.spare && spare::here(home, &fs::read(home.join("key"))?).is_some() {
        fs::remove_file(home.join("spare"))?;
    }
    if stolen {
        devices::here(shelf, home)?;
        signed(shelf, home)?;
        Ours::from(&new)?.swap(shelf, &mut Folder::new(next.made.at.clone()))?;
        Ours::from(&was)?.clear(&next.made.at)?;
    }
    if let Some(before) = &state.now {
        kept::retire(&before.at, &before.id)?;
    }
    state.now = state.next.take().map(|next| next.made);
    state.save(home)
}
/// Signs a shelf that was signed before, as whoever you are now.
fn signed(shelf: &Shelf, home: &Path) -> R<()> {
    if shelf.own("signer")?.is_some() { sign::refresh(shelf, home) } else { Ok(()) }
}
