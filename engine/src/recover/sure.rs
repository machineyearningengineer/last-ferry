//! From the moment a code is typed back: it counts, and everything that follows from it is done, however often we're stopped.
use super::{
    Answer, Code, FILE, Folder, Ours, Path, R, Shelf, State, back, devices, disk, fs, hex, json, kept, ours,
    secret_now, sign, spare, status, unhex,
};

/// Typing it back is what makes it count.
pub(super) fn check(shelf: &Shelf, home: &Path, state: &mut State, code: &Code) -> R<Answer> {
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
pub(super) fn finish(state: &mut State, shelf: &Shelf, home: &Path) -> R<()> {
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
pub(super) fn signed(shelf: &Shelf, home: &Path) -> R<()> {
    if shelf.own("signer")?.is_some() { sign::refresh(shelf, home) } else { Ok(()) }
}
