//! Turns a ferry that's sharing into a newer one, without shutting the door.
//!
//! Nothing here fetches anything. Somebody puts a new program where the old one was, and this notices. The new one is
//! tried first, on the same folder, while the old one carries on. That also reads whatever the new one needs, so it has
//! nothing left to do when it takes over. Then the old one finishes what it's sending and becomes the new one: the same
//! process, holding the same open port. Anybody who calls in between waits a moment, and nobody is turned away.
use crate::{R, scan, shelf::Shelf};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use std::{
    env, fs,
    io::{ErrorKind, Read},
    net::{TcpListener, TcpStream},
    os::{
        fd::{AsFd, OwnedFd},
        unix::{fs::MetadataExt, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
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
/// A new index may take time to build, but a stuck check must not block later replacements.
const PROBE: Duration = Duration::from_secs(15 * 60);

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
type Stamp = (u64, u64, u64, i64, i64, u32);
fn stamp(at: &Path) -> Option<Stamp> {
    let m = fs::metadata(at).ok()?;
    Some((m.dev(), m.ino(), m.size(), m.mtime(), m.mtime_nsec(), m.mode()))
}

/// Keep a failed replacement out of service until someone replaces or repairs it.
/// A missing file or an unplugged drive is not a new program and does not spend or restore a try.
#[derive(Default)]
struct Attempts {
    failed: Option<Stamp>,
    count: u8,
}
impl Attempts {
    fn stopped(&self, file: Stamp) -> bool {
        self.failed == Some(file) && self.count >= 3
    }
    fn failure(&mut self, file: Stamp) {
        if self.failed != Some(file) {
            self.failed = Some(file);
            self.count = 0;
        }
        self.count += 1;
    }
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
    let mut attempts = Attempts::default();
    loop {
        sleep(wait);
        let now = stamp(&me);
        // Two looks that agree, so half a file is never tried.
        if now != last {
            (last, wait, said) = (now, OFTEN, None);
            continue;
        }
        if let Some(file) = now.filter(|&file| Some(file) != known && !attempts.stopped(file)) {
            if let Some(why) = away() {
                if said != now {
                    eprintln!("ferry: there's a new version, but {why}. It's tried again by itself");
                }
                (said, wait) = (now, (wait * 2).min(LATER));
                continue;
            }
            let done = tried(&me, file, folder, home);
            if stamp(&me) != now || away().is_some() {
                continue; // it left while the new one was reading, which isn't the new one's fault
            }
            // A successful exec never returns. A different file needs its own probe.
            if let Err(e) = done.and_then(|()| become_it(&me, file, desk, door)) {
                if stamp(&me) != now {
                    continue;
                }
                attempts.failure(file);
                if attempts.stopped(file) {
                    eprintln!(
                        "ferry: the new version failed three times. Still serving with this one. Replace the file to try again."
                    );
                    wait = OFTEN;
                    continue;
                }
                if attempts.count == 1 {
                    eprintln!("ferry: there's a new version, but {e}. Carrying on with this one and trying again");
                }
                wait = OFTEN * (1 << attempts.count);
            }
        }
    }
}
/// Has the new one read the folder. A program that can't do that doesn't get to share it.
fn tried(new: &Path, file: Stamp, folder: &Path, home: &Path) -> R<()> {
    let mut ask = Command::new(new);
    ask.arg("look").arg(folder).arg("--data").arg(home).arg("--json").env_remove(DOOR);
    probe(&mut ask, PROBE, || stamp(new) == Some(file))
}

fn probe(ask: &mut Command, limit: Duration, current: impl Fn() -> bool) -> R<()> {
    let mut child = ask
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("it won't start: {e}"))?;
    let result = report(&mut child, limit, current);
    if result.is_err() {
        // Only stop the check we launched. Never signal the serving process or the replacement by name.
        let _ = child.kill();
        child.wait()?;
    }
    result
}

/// Drain the pipe while waiting. Waiting for exit first deadlocks large reports.
/// Waiting for EOF first hangs if the child stalls or leaves a writer open.
fn report(child: &mut Child, limit: Duration, current: impl Fn() -> bool) -> R<()> {
    let mut stdout = child.stdout.take().ok_or("the check has no output pipe")?;
    fcntl_setfl(&stdout, fcntl_getfl(&stdout)? | OFlags::NONBLOCK)?;
    let (mut output, mut buffer) = (Vec::new(), [0; 16384]);
    let start = Instant::now();
    loop {
        if !current() {
            return Err("the file changed during the check".into());
        }
        if start.elapsed() >= limit {
            return Err("the folder check took too long".into());
        }
        match stdout.read(&mut buffer) {
            Ok(0) => {
                if let Some(status) = child.try_wait()? {
                    // 1 means it found damage, and that isn't the program's fault.
                    if matches!(status.code(), Some(0 | 1))
                        && serde_json::from_slice::<serde_json::Value>(&output).is_ok()
                    {
                        return Ok(());
                    }
                    return Err("it can't open this folder".into());
                }
            }
            Ok(n) => {
                if output.len() + n > 16 * 1024 * 1024 {
                    return Err("the folder check returned too much data".into());
                }
                output.extend_from_slice(&buffer[..n]);
                continue;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        sleep(Duration::from_millis(25));
    }
}
/// Only comes back if it didn't work.
fn become_it(new: &PathBuf, checked: Stamp, desk: &Desk, door: &TcpListener) -> R<()> {
    let port = door.local_addr()?.port();
    let door = OwnedFd::from(door.try_clone()?);
    desk.leaving.store(true, SeqCst);
    // The door may be waiting for the next caller, so be that caller.
    let _ = TcpStream::connect(("127.0.0.1", port));
    let start = Instant::now();
    while (!desk.held.load(SeqCst) || desk.busy.load(SeqCst) > 0) && start.elapsed() < FINISH {
        sleep(Duration::from_millis(10));
    }
    // Transfers can take seconds to drain. Don't hand the port to a different replacement.
    if stamp(new) != Some(checked) {
        desk.leaving.store(false, SeqCst);
        return Err("the replacement changed while transfers were finishing".into());
    }
    let why = Command::new(new).args(env::args_os().skip(1)).env(DOOR, "stdin").stdin(Stdio::from(door)).exec();
    desk.leaving.store(false, SeqCst);
    Err(format!("it won't start: {why}").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(script: &str, limit: Duration) -> R<()> {
        probe(Command::new("sh").args(["-c", script]), limit, || true)
    }

    #[test]
    fn a_stuck_check_is_bounded_even_if_it_closed_stdout() {
        for script in ["exec sleep 20", "printf '{}'; exec 1>&-; exec sleep 20"] {
            let start = Instant::now();
            let err = check(script, Duration::from_millis(150)).unwrap_err();
            assert!(err.to_string().contains("took too long"));
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }

    #[test]
    fn drain_a_full_pipe_and_still_check_the_report_and_exit_status() {
        let limit = Duration::from_secs(8);
        check("printf '%262144s{}' ''; exit 1", limit).unwrap();
        for script in ["printf '{}'; exit 2", "printf '{'", "printf '{}{}'", "exit 0"] {
            assert!(check(script, limit).is_err());
        }
    }

    #[test]
    fn only_a_different_file_gets_another_budget() {
        let bad = (10, 20, 30, 40, 50, 0o755);
        let replacement = (10, 21, 30, 40, 50, 0o755);
        let mut attempts = Attempts::default();
        for _ in 0..3 {
            assert!(!attempts.stopped(bad));
            attempts.failure(bad);
        }
        for _ in 0..100 {
            assert!(attempts.stopped(bad));
            assert!(!attempts.stopped(replacement));
        }
        attempts.failure(replacement);
        assert_eq!(attempts.count, 1);
        assert!(!attempts.stopped(replacement));
    }

    #[test]
    fn an_abandoned_replacement_releases_the_door() {
        let door = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let desk = Desk::default();
        desk.held.store(true, SeqCst);
        let absent = PathBuf::new();
        let result = become_it(&absent, (10, 20, 30, 40, 50, 0o755), &desk, &door);
        assert!(result.unwrap_err().to_string().contains("replacement changed"));
        assert!(!desk.leaving());
    }
}
