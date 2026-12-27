//! Turns a ferry that's sharing into a newer one, without shutting the door.
//!
//! Nothing here fetches anything. Somebody puts a new program where the old one was, and this notices. The new one is
//! tried first, on the same folder, while the old one carries on. That also reads whatever the new one needs, so it has
//! nothing left to do when it takes over. Then the old one finishes what it's sending and becomes the new one: the same
//! process, holding the same open port. Anybody who calls in between waits a moment, and nobody is turned away.
use crate::{R, scan, shelf::Shelf};
use std::{
    env, fs,
    net::{TcpListener, TcpStream},
    os::{
        fd::{AsFd, OwnedFd},
        unix::{fs::MetadataExt, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    thread::sleep,
    time::{Duration, Instant},
};

/// Says that standard input is an open door, not somebody typing.
const DOOR: &str = "FERRY_DOOR";
const OFTEN: Duration = Duration::from_secs(1);
/// The longest wait for a drive that's away.
const LATER: Duration = Duration::from_secs(60);
/// How long to finish what's being sent. After that they carry on from the byte they got to.
const FINISH: Duration = Duration::from_secs(30);

/// Whether this ferry took over from an older one, so there's nothing to introduce.
pub fn took_over() -> bool {
    env::var_os(DOOR).is_some()
}
/// The door the last one left open.
pub(crate) fn door() -> Option<TcpListener> {
    took_over().then(|| std::io::stdin().as_fd().try_clone_to_owned().ok().map(TcpListener::from))?
}

/// Who's being answered, and whether it's time to stop.
#[derive(Default)]
pub(crate) struct Desk {
    busy: AtomicUsize,
    leaving: AtomicBool,
    /// Nobody else is being let in.
    held: AtomicBool,
}
/// One answer on its way out.
pub(crate) struct Busy<'a>(&'a Desk);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, SeqCst);
    }
}
impl Desk {
    /// Somebody came in.
    pub(crate) fn enter(&self) {
        self.busy.fetch_add(1, SeqCst);
    }
    /// The one who came in.
    pub(crate) fn guest(&self) -> Busy<'_> {
        Busy(self)
    }
    pub(crate) fn start(&self) -> Busy<'_> {
        self.enter();
        Busy(self)
    }
    /// Before letting the next one in. While this ferry is leaving, whoever calls waits at the door for the new one.
    pub(crate) fn hold(&self) {
        while self.leaving() {
            self.held.store(true, SeqCst);
            sleep(Duration::from_millis(10));
        }
        self.held.store(false, SeqCst);
    }
    pub(crate) fn leaving(&self) -> bool {
        self.leaving.load(SeqCst)
    }
}

/// Which file a program is. Putting another one there changes at least one of these.
type Stamp = (u64, u64, i64, i64);
fn stamp(at: &Path) -> Option<Stamp> {
    let m = fs::metadata(at).ok()?;
    Some((m.ino(), m.size(), m.mtime(), m.mtime_nsec()))
}

/// Watches this program's own file, for as long as it runs.
pub(crate) fn watch(desk: &Desk, door: &TcpListener, folder: &Path, home: &Path) {
    let Ok(me) = env::current_exe() else { return };
    let known = stamp(&me);
    let mut last = known;
    // We look for the folder's drive ourselves. A new version that keeps another index has never seen this folder, so it
    // would take one that's away for an empty shelf, and share that.
    let away = || Shelf::open(home, folder).and_then(|shelf| scan::plugged(&shelf)).err();
    let (mut wait, mut said) = (OFTEN, None);
    loop {
        sleep(wait);
        let now = stamp(&me);
        // Two looks that agree, so half a file is never tried.
        if now != last {
            (last, wait, said) = (now, OFTEN, None);
            continue;
        }
        if now.is_some() && now != known {
            if let Some(why) = away() {
                if said != now {
                    eprintln!("ferry: there's a new version, but {why}. It's tried again by itself");
                }
                (said, wait) = (now, (wait * 2).min(LATER));
                continue;
            }
            let done = tried(&me, folder, home);
            if stamp(&me) != now || away().is_some() {
                continue; // it left while the new one was reading, which isn't the new one's fault
            }
            // A successful exec never returns. A failure leaves the candidate eligible for retry.
            if let Err(e) = done.and_then(|()| become_it(&me, desk, door)) {
                if said != now {
                    eprintln!("ferry: there's a new version, but {e}. Carrying on with this one and trying again");
                }
                (said, wait) = (now, (wait * 2).min(LATER));
            }
        }
    }
}
/// Has the new one read the folder. A program that can't do that doesn't get to share it.
fn tried(new: &PathBuf, folder: &Path, home: &Path) -> R<()> {
    let mut ask = Command::new(new);
    ask.arg("look").arg(folder).arg("--data").arg(home).arg("--json").env_remove(DOOR);
    let done = ask.stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| format!("it won't start: {e}"))?;
    // 1 means it found damage, and that isn't the program's fault.
    let fine =
        matches!(done.status.code(), Some(0 | 1)) && serde_json::from_slice::<serde_json::Value>(&done.stdout).is_ok();
    if fine { Ok(()) } else { Err("it can't open this folder".into()) }
}
/// Only comes back if it didn't work.
fn become_it(new: &PathBuf, desk: &Desk, door: &TcpListener) -> R<()> {
    let port = door.local_addr()?.port();
    let door = OwnedFd::from(door.try_clone()?);
    desk.leaving.store(true, SeqCst);
    // The door may be waiting for the next caller, so be that caller.
    let _ = TcpStream::connect(("127.0.0.1", port));
    let start = Instant::now();
    while (!desk.held.load(SeqCst) || desk.busy.load(SeqCst) > 0) && start.elapsed() < FINISH {
        sleep(Duration::from_millis(10));
    }
    let why = Command::new(new).args(env::args_os().skip(1)).env(DOOR, "stdin").stdin(Stdio::from(door)).exec();
    desk.leaving.store(false, SeqCst);
    Err(format!("it won't start: {why}").into())
}
