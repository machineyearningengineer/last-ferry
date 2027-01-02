//! Replaces the Mac app with a newer one when you ask, and puts the old one back by itself if the new one doesn't start.
//! The rules are in `ferry-renewal`. This is the part with files, programs and a network in it.
mod feed;
mod keep;
mod line;
mod note;
mod place;
mod seal;
mod stage;
mod start;

pub use feed::{Feed, Newest};
use ferry_core::PublicKey;
use ferry_renewal::{Channel, Version, Want};
pub use keep::{Opening, Show, help};
pub use note::Promise;
pub use place::{Lock, Place};
use seal::Look;
pub use seal::{Seal, about, seal, whole};
use serde_json::{Value, json};
pub use stage::take;
pub use start::Found;
use std::{
    ffi::OsString,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Anything that can go wrong, in words for whoever asked.
pub type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// The computer this was built for, as a download names it.
pub const TARGET: &str = if cfg!(target_arch = "aarch64") { "macos-arm64" } else { "macos-x64" };
/// Where the helper is, inside the app.
const KEEPER: &str = "Contents/Helpers/ferry-keeper";
/// Held for as long as the app runs. The helper waits for the other end to close, which it does however the app ends.
/// The helper itself is kept too, because there's never a second one while the first is waiting.
static HOLD: Mutex<Option<Child>> = Mutex::new(None);
/// Stops whatever is being fetched now.
static STOP: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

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
        "update-stop" => |_, _| {
            stop();
            Ok(json!(true))
        },
        "update-heard" => |at, _| start::heard(at).map(|()| json!(true)),
        "update-restart" => |at, _| restart(at),
        "update-channel" => |at, told| {
            let channel = channel(told)?;
            at.follow(channel)?;
            note::choose(channel).map(|()| json!(true))
        },
        "update-begin" => begin,
        "update-ready" => |at, _| at.ready().map(|()| json!(true)),
        "update-quit" => |at, _| at.quit().map(|()| json!(true)),
        _ => return None,
    };
    Some(Place::mine().and_then(|at| does(&at, &serde_json::from_str(told)?)))
}
/// How long to leave between two looks nobody pressed a button for.
const DAY: u64 = 86_400_000;
/// Milliseconds, as a screen counts them.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() * 1000)
}
/// Whether it's been a day since `asked`. A clock that was put back counts too, or it might never be.
fn due(asked: u64, now: u64) -> bool {
    now.checked_sub(asked).is_none_or(|gone| gone >= DAY)
}
/// Which version this is, whether another is waiting, and whether one had to be taken back. Nothing leaves the computer.
fn state(at: &Place, told: &Value) -> R<Value> {
    let (journal, now) = (at.read(), now());
    Ok(json!({
        "version": Mine::of(&at.app).called,
        "waiting": waiting(at, Look::Program),
        "failed": journal.as_ref().and_then(|j| j.news()),
        "now": now,
        "due": due(told.get("asked").and_then(Value::as_u64).unwrap_or_default(), now),
    }))
}
/// The version that only needs a restart, if the publisher's note is still about exactly that one.
fn waiting(at: &Place, look: Look) -> Option<String> {
    let journal = at.read()?;
    stage::waiting(&journal)?;
    // Once it's in, what's beside it is the one to go back to, and that's never newer.
    at.may_go_in(&journal, note::chosen(), look)?;
    let [_, version] = journal.to;
    Some(version)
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
        return Ok(json!({ "version": mine.called, "channel": channel.to_string(), "newest": null, "at": now() }));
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
        "at": now(),
    }))
}
fn promised(at: &Place, me: &Mine, channel: Channel, feed: &Feed, newest: &Newest) -> R<Promise> {
    if let Some(why) = at.stuck() {
        return Err(why.into());
    }
    let mine = Version::read(&me.called).ok_or("You built this Ferry yourself, so it doesn’t update itself")?;
    let failed = at.read().map(|j| j.failed).unwrap_or_default();
    feed.build(newest, &Want { key: me.key, mine, channel, target: TARGET, failed: &failed })
}
fn stop() {
    if let Some(stop) = STOP.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        stop.store(true, Ordering::SeqCst);
    }
}
/// Fetches the newest and puts it beside this one. Nothing changes until the app restarts.
fn fetch(at: &Place, told: &Value) -> R<Value> {
    // First, so that stopping works from the moment it's offered.
    let stop = Arc::new(AtomicBool::new(false));
    *STOP.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&stop));
    let (channel, mine) = (channel(told)?, Mine::of(&at.app));
    let mut feed = Feed::new(&mine.feed)?;
    feed.stop = stop;
    let newest = feed.newest(channel, TARGET)?.ok_or("Nothing has been published there yet")?;
    let promise = promised(at, &mine, channel, &feed, &newest)?;
    let build = &promise.build;
    note::choose(channel)?;
    if waiting(at, Look::Everything).as_ref() != Some(&build.version) {
        at.prepare()?;
        let held = at.lock(Duration::from_secs(2)).ok_or("Ferry is already busy with an update")?;
        take(at, &promise, feed.zip(&newest)?, &held)?;
        // It was all here already, and was being checked.
        if feed.stop.load(Ordering::SeqCst) {
            at.throw_away()?;
            return Err("You stopped it. Nothing was changed".into());
        }
        remember(at);
    }
    Ok(json!({ "waiting": build.version }))
}
/// Starts the helper if an update is waiting. It does nothing until this app has closed. False, if there's none.
fn restart(at: &Place) -> R<Value> {
    if waiting(at, Look::Program).is_none() {
        return Ok(json!(false));
    }
    // Both are better heard now than after closing.
    if at.open_elsewhere(&inside(at)?)? {
        return Err("Another Ferry is open. Close it first".into());
    }
    if waiting(at, Look::Everything).is_none() {
        let _held = at.lock(Duration::from_secs(2)).ok_or("Ferry is already busy with an update")?;
        at.throw_away()?;
        return Err("The new version was damaged. Get it again".into());
    }
    keeper(at, &at.app.join(KEEPER)).map(|()| json!(true))
}
/// Without this an update is only lost if the app moves, which is no reason not to open or to refuse one.
fn remember(at: &Place) {
    if let Some(own) = note::OWN.get() {
        drop(at.follow_app(own));
    }
}
/// Said first thing. True if this version keeps failing and has to close, so that the old one can come back.
fn begin(at: &Place, told: &Value) -> R<Value> {
    if let Some(own) = told.get("note").and_then(Value::as_str) {
        note::own(own);
        remember(at);
    }
    if at.begin()? == Found::Fine {
        return Ok(json!(false));
    }
    // The old one's helper is the one that's known to work, if nothing has happened to it since.
    let old = at.read().and_then(|journal| at.may_come_back(&journal, Look::Everything));
    keeper(at, &old.map_or_else(|| at.app.clone(), |_| at.beside()).join(KEEPER)).map(|()| json!(true))
}
/// This program, as the app holds it.
fn inside(at: &Place) -> R<PathBuf> {
    Ok(std::env::current_exe()?.strip_prefix(&at.app).map_err(|_| "This Ferry isn’t where it was")?.into())
}
fn keeper(at: &Place, program: &Path) -> R<()> {
    let mut hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
    // Letting go of one that's waiting would tell it that this app has closed.
    if hold.as_mut().is_some_and(|keeper| matches!(keeper.try_wait(), Ok(None))) {
        return Ok(());
    }
    let channel = note::chosen().map_or_else(|| "none".into(), |channel| channel.to_string());
    let mut all: Vec<OsString> = vec![at.app.clone().into(), inside(at)?.into(), channel.into()];
    all.extend(std::env::args_os().skip(1));
    let mut keeper = Command::new(program);
    keeper.args(all).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    *hold = Some(keeper.spawn()?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DAY, due};

    #[test]
    fn it_looks_by_itself_once_a_day() {
        assert!(due(0, 9 * DAY), "never asked");
        assert!(!due(9 * DAY, 9 * DAY) && !due(9 * DAY, 10 * DAY - 1));
        assert!(due(9 * DAY, 10 * DAY));
        assert!(due(9 * DAY, 8 * DAY), "the clock was put back");
    }
}
