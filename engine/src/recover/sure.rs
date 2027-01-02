//! From the moment a code is typed back: it counts, and everything that follows from it is done, however often we're stopped.
use super::{
    Answer, Code, FILE, Folder, OWN_NAME, Ours, Path, R, Shelf, State, back, community, devices, disk, fs, group, hex,
    invite, json, kept, notes, older, olds, others, ours, secret_now, sign, spare, status, unhex,
};

/// Typing it back is what makes it count.
pub(super) fn check(shelf: &Shelf, home: &Path, state: &mut State, code: &Code) -> R<Answer> {
    let lock = code.lock()?;
    if let Some(next) = state.next.as_mut().filter(|next| !next.sure && next.made.id == lock.id) {
        if hex(&secret_now(home)) != next.ours.0 || hex(&fs::read(home.join("key"))?) != next.key.0 {
            return Err("Your devices or your key changed since you made that code. Make another one".into());
        }
        let mut copy = lock.open(&next.made.at)?;
        copy.checked = true;
        lock.close(&next.made.at, &copy)?;
        let (stolen, moved) = (next.ours.0 != next.ours.1, next.key.0 != next.key.1);
        next.sure = true;
        let (before, others) = (state.now.is_some(), others(shelf, home)?);
        state.save(home)?;
        let done = catch_up(state, shelf, home);
        let mut text = "That's right. This code works now".to_string();
        if !state.older.is_empty() {
            text += &older(state);
        } else if before {
            text += ", and the one before it doesn't";
        }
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
        if stolen && !others.is_empty() {
            text += ". ";
            text += OWN_NAME;
        }
        // Each link is somebody's own, and the stolen device was never told who has one. Ending them all would shut out
        // everybody you invited for nothing, so that's for you to say.
        if stolen && invite::anybody(home)? {
            text += ". Invitations still work. If one was on that device, look at `ferry guests FOLDER` and end it with `ferry \
                     uninvite`";
        }
        if stolen && community::hosting(home)? {
            text += ". If it's in a community of yours, take it out with `ferry community-remove`";
        }
        let left = state.live().is_some_and(|made| made.left);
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
        let data = json!({ "state": "works", "stolen": stolen, "key": moved, "left": stolen && left, "pending": state.next.is_some(), "older": olds(state), "others": others });
        let answer = Answer { well: done.is_ok(), ..Answer::new(data, text) };
        return Ok(if moved { spare::warn(answer, disk::key(home)?.lock()) } else { answer });
    }
    let Some(made) = state.live().filter(|made| made.id == lock.id) else {
        return Err("That's a recovery code, but not your latest one. Nothing changed".into());
    };
    lock.open(&made.at)?;
    let mut answer = status(state, shelf, home)?;
    if answer.well {
        answer.text = format!("That's your code, and it works{}", older(state));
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
        catch_up(&mut state, shelf, home)?;
        back::arrived(&mut state, shelf, home)
    });
    if let Err(e) = done {
        eprintln!("ferry: {e}");
    }
}
/// Looks where the folder is now, goes on with taking older copies away, and finishes what was started.
pub(super) fn catch_up(state: &mut State, shelf: &Shelf, home: &Path) -> R<()> {
    let notes = notes(shelf)?;
    state.follow(notes.as_deref());
    if state.retire(notes.as_deref()) {
        state.save(home)?;
    }
    finish(state, shelf, home, notes.as_deref())
}
/// Everything that follows from a code that's sure. Each step can be done twice, and nothing is thrown away before the copy
/// that has it was read back. The older code stops first: whatever somebody put in the folder, they can't keep that one.
fn finish(state: &mut State, shelf: &Shelf, home: &Path, notes: Option<&Path>) -> R<()> {
    if state.next.as_ref().is_none_or(|next| !next.sure) {
        return Ok(());
    }
    if let Some(before) = state.now.take() {
        state.older.push((before.at, before.id));
        state.save(home)?;
        state.retire(notes);
        state.save(home)?;
    }
    let next = state.next.as_ref().ok_or("couldn't finish")?;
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
    let mut left = Ok(0);
    if stolen {
        devices::here(shelf, home)?;
        signed(shelf, home)?;
        let at = notes.filter(|_| !next.made.at.is_dir()).unwrap_or(&next.made.at).to_path_buf();
        Ours::from(&was)?.clear(&at)?;
        kept::shut_out(&at, &was)?;
        // The folder is there, so from here on it's like any sync: one that can't be done is tried again with the next.
        left = Ours::from(&new)?.swap(shelf, &mut Folder::new(at));
        let was = group(&was);
        if !state.shut.contains(&was) {
            state.shut.push(was);
        }
    }
    state.now = state.next.take().map(|next| next.made);
    state.save(home)?;
    left.map(drop)
}
/// Signs a shelf that was signed before, as whoever you are now.
pub(super) fn signed(shelf: &Shelf, home: &Path) -> R<()> {
    if shelf.own("signer")?.is_some() { sign::refresh(shelf, home) } else { Ok(()) }
}
