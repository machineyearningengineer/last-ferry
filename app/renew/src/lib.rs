//! Replaces the Mac app with a newer one when you ask, and puts the old one back by itself if the new one doesn't start.
//! The rules are in `ferry-renewal`. This is the part with files, programs and a network in it.
mod feed;
mod keep;
mod place;
mod stage;

pub use feed::{Feed, Newest};
use ferry_core::PublicKey;
use ferry_renewal::{Channel, Step, Version, Want};
pub use keep::{Found, Opening};
pub use place::{Lock, Place, Seal, about, seal, whole};
use serde_json::{Value, json};
pub use stage::take;
use std::{
    ffi::OsString,
    os::unix::process::CommandExt,
    path::Path,
    process::{ChildStdin, Command, Stdio},
    sync::{Mutex, PoisonError},
    time::Duration,
};

/// Anything that can go wrong, in words for whoever asked.
pub type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// The computer this was built for, as a download names it.
pub const TARGET: &str = if cfg!(target_arch = "aarch64") { "macos-arm64" } else { "macos-x64" };
/// Where the helper is, inside the app.
const KEEPER: &str = "Contents/Helpers/ferry-keeper";
/// Held for as long as the app runs. The helper waits for the other end to close, which it does however the app ends.
static HOLD: Mutex<Option<ChildStdin>> = Mutex::new(None);

/// What an app says about itself in its own description, which its signature covers.
struct Mine {
    /// What it was stamped with. One you built yourself ends in `-dev`.
    called: String,
    key: Option<PublicKey>,
    feed: String,
}
impl Mine {
    fn of(app: &Path) -> Mine {
        let word = |key: &str| about(app, key).unwrap_or_default();
        Mine {
            called: word("FerryVersion"),
            key: PublicKey::read(&word("FerryUpdateKey")),
            feed: word("FerryUpdateFeed"),
        }
    }
}

/// What the app can ask for. Nothing, if it isn't one of these.
pub fn ask(name: &str, told: &str) -> Option<R<Value>> {
    let does: fn(&Place, &Value) -> R<Value> = match name {
        "update-state" => state,
        "update-look" => look,
        "update-take" => fetch,
        "update-heard" => |at, _| keep::heard(at).map(|()| json!(true)),
        "update-restart" => |at, _| restart(at),
        "update-begin" => |at, _| begin(at),
        "update-ready" => |at, _| at.ready().map(|()| json!(true)),
        _ => return None,
    };
    Some(Place::mine().and_then(|at| does(&at, &serde_json::from_str(told)?)))
}
/// Which version this is, whether another is waiting, and whether one had to be taken back. Nothing leaves the computer.
fn state(at: &Place, _: &Value) -> R<Value> {
    let journal = at.read();
    Ok(json!({
        "version": Mine::of(&at.app).called,
        "waiting": waiting(at),
        "failed": journal.as_ref().and_then(|j| j.news()),
    }))
}
/// The version that only needs a restart, if it's still the one that was checked.
fn waiting(at: &Place) -> Option<String> {
    let journal = at.read()?;
    stage::waiting(&journal)?;
    let [here, beside] = at.seals().map(|seal| seal.map(|seal| seal.print));
    let fits = matches!(journal.next(here.as_deref(), beside.as_deref()), Step::Begin | Step::Exchange);
    let [_, version] = journal.to;
    fits.then_some(version)
}
fn channel(told: &Value) -> R<Channel> {
    Ok(told.get("channel").and_then(Value::as_str).and_then(Channel::read).ok_or("There’s no channel like that")?)
}
/// The newest on a channel, beside what you have. `why` says what's in the way of installing it.
fn look(at: &Place, told: &Value) -> R<Value> {
    let (channel, mine) = (channel(told)?, Mine::of(&at.app));
    let feed = Feed::new(&mine.feed)?;
    let have = Version::read(&mine.called);
    let Some(newest) = feed.newest(channel, TARGET)? else {
        return Ok(json!({ "version": mine.called, "channel": channel.to_string(), "newest": null }));
    };
    let theirs = Version::read(&newest.version).ok_or("This version has an odd name")?;
    let how = match &have {
        None => "unknown",
        Some(have) if theirs.replaces(have) => "newer",
        Some(_) if newest.version == mine.called => "same",
        Some(_) => "older",
    };
    let why = if how == "newer" { promised(at, &mine, channel, &feed, &newest).err() } else { None };
    Ok(json!({
        "version": mine.called,
        "channel": channel.to_string(),
        "newest": newest.version,
        "published": newest.published,
        "notes": newest.notes,
        "how": how,
        "why": why.map(|why| why.to_string()),
    }))
}
fn promised(at: &Place, me: &Mine, channel: Channel, feed: &Feed, newest: &Newest) -> R<ferry_renewal::Build> {
    if let Some(why) = at.stuck() {
        return Err(why.into());
    }
    let mine = Version::read(&me.called).ok_or("You built this Ferry yourself, so it doesn’t update itself")?;
    let failed = at.read().map(|j| j.failed).unwrap_or_default();
    feed.build(newest, &Want { key: me.key, mine, channel, target: TARGET, failed: &failed })
}
/// Fetches the newest and puts it beside this one. Nothing changes until the app restarts.
fn fetch(at: &Place, told: &Value) -> R<Value> {
    let (channel, mine) = (channel(told)?, Mine::of(&at.app));
    let feed = Feed::new(&mine.feed)?;
    let newest = feed.newest(channel, TARGET)?.ok_or("Nothing has been published there yet")?;
    let build = promised(at, &mine, channel, &feed, &newest)?;
    if waiting(at).as_ref() != Some(&build.version) {
        at.prepare()?;
        let held = at.lock(Duration::from_secs(2)).ok_or("Ferry is already busy with an update")?;
        take(at, &build, feed.zip(&newest)?, &held)?;
    }
    Ok(json!({ "waiting": build.version }))
}
/// Starts the helper if an update is waiting. It does nothing until this app has closed. False, if there's none.
fn restart(at: &Place) -> R<Value> {
    if waiting(at).is_none() {
        return Ok(json!(false));
    }
    keeper(at, &at.app.join(KEEPER)).map(|()| json!(true))
}
/// Said first thing. True if this version keeps failing and has to close, so that the old one can come back.
fn begin(at: &Place) -> R<Value> {
    if at.begin()? == Found::Fine {
        return Ok(json!(false));
    }
    // The old one's helper is the one that's known to work.
    let old = at.beside().join(KEEPER);
    keeper(at, &if old.exists() { old } else { at.app.join(KEEPER) }).map(|()| json!(true))
}
fn keeper(at: &Place, program: &Path) -> R<()> {
    let me = std::env::current_exe()?;
    let inside = me.strip_prefix(&at.app).map_err(|_| "This Ferry isn’t where it was")?;
    let mut all: Vec<OsString> = vec![at.app.clone().into(), inside.into()];
    all.extend(std::env::args_os().skip(1));
    let mut keeper = Command::new(program);
    keeper.args(all).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    *HOLD.lock().unwrap_or_else(PoisonError::into_inner) = keeper.spawn()?.stdin.take();
    Ok(())
}
