//! Your own chapters on all your devices, without asking for each one. A device fetches what it wants from the others, and
//! nobody pushes. So a phone that's short of room is never sent a shelf, and a device you removed has nothing to ask with.
use crate::{
    R,
    action::Asked,
    coming::{self, Note},
    copy::{Copier, Done, KEEP, link},
    disk, near,
    ours::{Device, Ours},
    shelf::{Shelf, Waits},
    size,
};
use ferry_core::{Print, PublicKey, verdict::fits};
use std::{
    path::Path,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const PHONE: &str = "phone";
const COMPUTER: &str = "computer";
/// What a device says it is, and what it says when its shelf changed or it was opened.
const KIND: &str = "kind";
const LIST: &str = "list";

/// Whether this device pays for what it fetches, or was asked to use little. Its system says so, and it's true until it says
/// something else. Nobody wrote it down, because it's about the network you're on now.
static METERED: AtomicBool = AtomicBool::new(false);
pub(crate) fn metered() -> bool {
    METERED.load(Ordering::Acquire)
}
pub(crate) fn meter(yes: bool) {
    if METERED.swap(yes, Ordering::AcqRel) != yes {
        nudge();
    }
}

/// How many times somebody had news. Whoever swaps with your other devices waits here, so they don't wait a whole minute.
static NEWS: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
/// Lets a few things that happen together be one round.
const SETTLE: Duration = Duration::from_millis(500);
pub(crate) fn nudge() {
    *NEWS.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    NEWS.1.notify_all();
}
/// Waits for news, but no longer than this. `seen` is how much there was last time. Says whether there was any.
pub(crate) fn rest(seen: &mut u64, most: Duration) -> bool {
    let (until, mut now) = (Instant::now() + most, NEWS.0.lock().unwrap_or_else(PoisonError::into_inner));
    while *now == *seen {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        now = NEWS.1.wait_timeout(now, left).unwrap_or_else(PoisonError::into_inner).0;
    }
    drop(now);
    thread::sleep(SETTLE);
    *seen = *NEWS.0.lock().unwrap_or_else(PoisonError::into_inner);
    true
}

/// What this device was told it is, or what it was built for.
fn kind(shelf: &Shelf) -> R<String> {
    let built = if cfg!(any(target_os = "ios", target_os = "android")) { PHONE } else { COMPUTER };
    Ok(shelf.own(KIND)?.unwrap_or_else(|| built.into()))
}
pub(crate) fn is_phone(shelf: &Shelf, key: &str) -> R<bool> {
    Ok(shelf.said_of(key.as_bytes(), KIND)?.as_deref() == Some(PHONE))
}
/// Tells the others what this device is, and that there's something to look at. `opened` is when its app last came up, because
/// a phone can only be asked while it's awake.
pub(crate) fn here(shelf: &Shelf, me: &str) -> R<()> {
    shelf.say(me.as_bytes(), KIND, &kind(shelf)?)?;
    let parts = ["newest", "all newest", "opened"].map(|name| shelf.own(name));
    let parts = parts.into_iter().collect::<R<Vec<_>>>()?;
    let now = Print::of(&serde_json::to_vec(&parts)?).to_string();
    shelf.say(me.as_bytes(), LIST, now.get(..16).unwrap_or_default())
}
/// Keeps what you chose: what this device is, and whose chapters come here whole.
pub(crate) fn choose(shelf: &Shelf, a: &Asked) -> R<()> {
    let one = |name, all: &[&str]| match a.text(name) {
        Some(said) if !all.contains(&said) => Err(format!("--{name} is one of {}", all.join(", "))),
        said => Ok(said),
    };
    let (kind, bring) = (one("as", &[PHONE, COMPUTER])?, one("bring", &["phones", "all", "none"])?);
    if let Some(kind) = kind {
        shelf.set(KIND, kind)?;
    }
    if let Some(bring) = bring {
        shelf.set("bring", bring)?;
    }
    if kind.or(bring).is_some() {
        shelf.unset_all("whole ")?;
        let_sleep(shelf)?;
        nudge();
    }
    Ok(())
}
/// Whose chapters come here whole: `phones`, `all` or `none`. A computer has the room for what's on your phone. A phone
/// lists everything, and fetches what you open.
pub(crate) fn brought(shelf: &Shelf) -> R<String> {
    let usual = if kind(shelf)? == PHONE { "none" } else { "phones" };
    Ok(shelf.own("bring")?.unwrap_or_else(|| usual.into()))
}
fn brings(shelf: &Shelf, key: &str) -> R<bool> {
    Ok(match brought(shelf)?.as_str() {
        "all" => true,
        "none" => false,
        _ => is_phone(shelf, key)?,
    })
}

/// What one of your devices has listed here that would come if its chapters came whole.
fn waits(shelf: &Shelf, key: &str) -> R<Waits> {
    let Some(Ok(place)) = near::link(shelf, key)?.map(|at| link(&at)) else { return Ok(Waits::default()) };
    shelf.waits(&place.by.to_string())
}
/// Why that can't all come, if it can't. What's already on its way needs its room too.
fn short(shelf: &Shelf, some: &Waits, keep: u64) -> R<Option<String>> {
    let (need, free) = (some.bytes.saturating_add(shelf.on_its_way()?), disk::free(&shelf.root)?);
    let fine = some.works == 0 || fits(need.saturating_add(some.biggest), keep, free);
    let (need, free, keep) = (size(need), size(free), size(keep));
    Ok((!fine).then(|| format!("There isn't room for all of it. That needs {need}, and {free} is free. Ferry always leaves {keep} alone. What you open still comes")))
}
/// How much would come if you turned that on, before you do. And once it's on, why it can't all come.
pub(crate) fn offers(shelf: &Shelf, me: &str, keep: u64) -> R<(String, String)> {
    let (phone, mut rest, mut why) = (kind(shelf)? == PHONE, 0u64, String::new());
    for (key, _) in shelf.devices()?.into_iter().filter(|(key, _)| key != me) {
        if brings(shelf, &key)? {
            why = short(shelf, &waits(shelf, &key)?, keep)?.unwrap_or(why);
        } else if phone || is_phone(shelf, &key)? {
            rest = rest.saturating_add(waits(shelf, &key)?.bytes);
        }
    }
    Ok((if rest > 0 { size(rest) } else { String::new() }, why))
}

/// What was only coming by itself goes back to being listed, if its device's chapters don't come here whole any more. One you
/// opened still comes, and one you paused stays as it was.
fn let_sleep(shelf: &Shelf) -> R<()> {
    for note in shelf.coming()?.into_iter().filter_map(|release| Note::open(&shelf.root, release)) {
        let over = note.only_from(&shelf.root).map_or(Ok(false), |key| brings(shelf, &key).map(|yes| !yes))?;
        if over || note.asleep {
            coming::rest(shelf, &note.release)?;
        }
    }
    Ok(())
}

/// Swaps with one of your devices where it was last, or where it is now if that's close by. Also says where that was. A phone
/// that's asleep isn't trouble. It calls once it's opened.
pub(crate) fn reach(shelf: &Shelf, ours: &Ours, key: &str, said: &str) -> R<(String, Option<R<usize>>)> {
    let at = near::known(shelf, key, said)?;
    let mut there = Device::at(&at, ours)?;
    match ours.swap(shelf, &mut there) {
        Err(_) if there.0.dial_failed && is_phone(shelf, key)? => Ok((at, None)),
        Err(e) if there.0.dial_failed => Ok(match near::look(shelf, ours, key, said)? {
            Some((now, heard)) => (now, Some(Ok(heard))),
            None => (at, Some(Err(e))),
        }),
        heard => Ok((at, Some(heard))),
    }
}

impl Copier<'_> {
    /// Lists what one of your devices has, if everybody's is wanted (`all`) or its chapters come here whole.
    pub(crate) fn pull_mine(&self, key: &str, at: &str, all: bool, done: &mut Done) -> R<()> {
        let_sleep(self.shelf)?; // that device may be something else now
        let brings = brings(self.shelf, key)? && self.shelf.looked()?;
        if !(all || brings) {
            return Ok(());
        }
        let (mark, now) = (format!("whole {key}"), self.shelf.said_of(key.as_bytes(), LIST)?.unwrap_or_default());
        let listed = self.follow(at, None, done);
        // Written down last, so being stopped halfway only means it's looked at again.
        if brings && (done.queued > 0 || self.shelf.own(&mark)?.as_ref() != Some(&now)) {
            let fit = self.wake_all(key, link(at)?.by)?;
            if listed.is_ok() && fit {
                self.shelf.set(&mark, &now)?;
            }
        }
        listed
    }
    /// Wakes what one device has listed here, except what was here once, however it got here. So what you stopped, deleted,
    /// changed or let go of to make room doesn't come back until you open it. A chapter with files that nobody here can open waits too.
    /// If they don't all fit, none of them comes and this says no, so it's looked at again once there's room.
    fn wake_all(&self, key: &str, by: PublicKey) -> R<bool> {
        let (root, some) = (&self.shelf.root, self.shelf.waits(&by.to_string())?);
        if let Some(why) = short(self.shelf, &some, self.keep)? {
            (self.say)(&why);
            return Ok(false);
        }
        if some.works > 0 {
            (self.say)(&format!("{} to come, {}. {} free", some.works, size(some.bytes), size(disk::free(root)?)));
        }
        for release in self.shelf.asleep()? {
            let Some(note) = Note::open(root, release).filter(|n| n.turn > 0) else { continue };
            let theirs = link(&note.from).is_ok_and(|place| place.by == by);
            if theirs && !self.shelf.came_once(&release)? && coming::opens(&note, root) {
                if !brings(self.shelf, key)? {
                    break; // you turned it off meanwhile
                }
                note.by_itself(root, key)?;
                note.wake(self.shelf)?;
                nudge(); // somebody has to fetch it now
            }
        }
        Ok(true)
    }
}

impl Note {
    /// What comes by itself waits while every byte costs something, unless you're reading it.
    pub(crate) fn waits_for_wifi(&self, root: &Path) -> bool {
        metered() && self.idle(root)
    }
}

/// Fetches what came by itself and what you opened, for a program that's sharing. Anything else you asked for waits for
/// `ferry resume`. It goes on beside the rounds, so a long chapter doesn't hold them up.
pub(crate) fn carrier(shelf: &Shelf, home: &Path) -> impl Fn() + use<> {
    let (root, home, busy) = (shelf.root.clone(), home.to_path_buf(), Arc::new(AtomicBool::new(false)));
    move || {
        if busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let (root, home, busy) = (root.clone(), home.clone(), busy.clone());
        thread::spawn(move || {
            if let Err(e) = carry(&root, &home) {
                eprintln!("ferry: {e}");
            }
            busy.store(false, Ordering::Release);
        });
    }
}
fn carry(root: &Path, home: &Path) -> R<()> {
    let shelf = Shelf::open(home, root)?;
    let mine =
        |n: &Note| n.came_by_itself(root) || n.reading(root).is_some() || coming::opened(root).contains(&n.release);
    if !coming::all(&shelf)?.iter().any(|n| mine(n) && !n.held(root)) {
        return Ok(());
    }
    let copier = Copier { shelf: &shelf, home, keep: KEEP, say: &|_| {} };
    copier.carry_selected(&mut Done::default(), &mine, true)
}

#[cfg(test)]
mod before;
#[cfg(test)]
mod paid;
#[cfg(test)]
mod roomy;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::private::Private;
    use serde_json::{Map, Value, json};
    use std::{fs, thread::sleep};

    fn until(what: impl Fn() -> bool, secs: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            if what() {
                return true;
            }
            sleep(Duration::from_millis(50));
        }
        what()
    }
    fn ask(app: &Private, name: &str, told: &Value) -> Value {
        app.room().ask(name, told.as_object().unwrap_or(&Map::new())).unwrap()
    }
    fn open(app: &mut Private, name: &str) {
        app.open(name).unwrap();
        assert!(until(|| ask(app, "looking", &json!({}))["now"] != json!(true), 30));
    }
    fn page(folder: &Path, name: &str, last: u8) {
        let mut raw = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0".to_vec();
        raw.push(last);
        fs::create_dir_all(folder.join(name)).unwrap();
        fs::write(folder.join(name).join("1.png"), raw).unwrap();
    }

    /// In a program of its own, because what the network costs is true for everything in one.
    #[test]
    fn a_phones_own_files_come_to_the_mac_once_it_costs_nothing() {
        const ALONE: &str = "FERRY_TEST_APPS";
        if std::env::var_os(ALONE).is_none() {
            let name = "everywhere::tests::a_phones_own_files_come_to_the_mac_once_it_costs_nothing";
            let mut again = std::process::Command::new(std::env::current_exe().unwrap());
            assert!(again.args(["--exact", name, "--nocapture"]).env(ALONE, "1").status().unwrap().success());
            return;
        }
        let base = std::env::temp_dir().join(format!("ferry-apps-{}", std::process::id()));
        let folders = ["Desk", "Phone"].map(|name| base.join(name).join("shelf"));
        let mut apps = folders.clone().map(|at| Private::new(at.clone(), at.with_file_name("home")));
        let [desk, phone] = &mut apps;
        open(desk, "Desk");
        open(phone, "Phone");
        ask(phone, "sync", &json!({"as": "phone"}));
        page(&folders[0], "Mine", 1);
        page(&folders[1], "One", 2);
        open(desk, "Desk");
        open(phone, "Phone");
        let link = ask(desk, "pair", &json!({}))["link"].clone();
        assert_eq!(ask(phone, "join", &json!({"link": link}))["with"], "Desk");
        let work = |title: &str| {
            let works = ask(desk, "shelf", &json!({}))["works"].as_array().unwrap().clone();
            works.into_iter().find(|w| w["title"] == title)
        };
        assert!(until(|| work("One").is_some_and(|w| w["away"] == ""), 30), "joining is enough");

        meter(true);
        page(&folders[1], "Two", 3);
        open(phone, "Phone"); // as it does when it comes to the front
        let two = || work("Two");
        assert!(until(|| two().is_some(), 30), "it's on the list");
        sleep(Duration::from_secs(2));
        assert!(two().is_some_and(|w| w["away"] != ""), "but waits while that costs something: {:?}", two());
        meter(false);
        assert!(until(|| two().is_some_and(|w| w["away"] == ""), 60), "and then it comes");
        assert_eq!(ask(phone, "shelf", &json!({}))["works"].as_array().unwrap().len(), 2, "the phone only has its own");
        drop(apps);
        let _ = fs::remove_dir_all(&base);
    }
}
