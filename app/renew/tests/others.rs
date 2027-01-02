//! More than one Ferry is open, or you're doing something else. Nothing changes under an open one, no second one is opened,
//! and nothing comes to the front twice.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Found, about};
use ferry_renewal::Phase;
use lab::{Lab, NEW, OLD, ends_with_old, keep, opening, staged, steps, until, version};
use std::{
    fs,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
#[test]
fn asking_twice_waits_for_it_to_close_like_asking_once() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let mut old = lab::open(&place, "asks twice").spawn().unwrap();
    while old.try_wait().unwrap().is_none() {
        assert_eq!(about(&place.app, "FerryVersion").as_deref(), Some(OLD), "it changed while it was open");
        thread::sleep(Duration::from_millis(50));
    }
    until("the new one to settle", || place.read().unwrap().phase == Phase::Good);
    assert_eq!(lab.trace(), ["old", "Ok(Bool(true))", "Ok(Bool(true))", "closes", "new"]);
}
#[test]
fn nothing_moves_under_another_one_that_is_open() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let mut other = lab::open(&place, "stays").spawn().unwrap();
    until("the other one", || !lab.trace().is_empty());
    keep(&place, 30_000);
    let now = (place.read().unwrap().phase, version(&place.app));
    // It says so before closing anything, too.
    lab::open(&place, "asks").status().unwrap();
    other.kill().unwrap();
    other.wait().unwrap();
    assert_eq!(now, (Phase::Staged, OLD.into()), "{:?}", lab.trace());
    assert!(lab.trace().last().unwrap().contains("Another Ferry is open"), "{:?}", lab.trace());
    // The update is still there for when the other one has closed.
    keep(&place, 30_000);
    assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Good, NEW.into()));
}
#[test]
fn going_back_waits_until_every_copy_has_closed() {
    let lab = Lab::new();
    let place = staged(&lab, "hangs");
    let mut other = None;
    let all = steps(&place, 2500, |step| match step {
        "GoBack" => {
            other = Some(lab::open(&place, "stays").spawn().unwrap());
            until("the other one", || lab.trace().len() == 3);
        }
        // This is when it's said that another one is open. It stays open for longer than one that's only closing.
        "Waiting" => {
            let mut other = other.take().unwrap();
            assert!(other.try_wait().unwrap().is_none(), "the other one closed by itself");
            assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Returning, NEW.into()));
            assert_eq!(lab.trace(), vec!["new".to_string(); 3]);
            other.kill().unwrap();
            other.wait().unwrap();
        }
        _ => {}
    });
    drop(other.take().map(|mut other| (other.kill(), other.wait())));
    // It's said once, and once that one has closed, the old one comes back without anybody asking.
    assert_eq!(all.iter().filter(|step| *step == "Waiting").count(), 1, "{all:?}");
    assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Returned, OLD.into()));
    ends_with_old(&lab);
}
/// You may have closed what the first helper said, and then opened Ferry again. That has to say it again.
#[test]
fn opening_it_again_while_it_waits_says_so_again() {
    let lab = Lab::new();
    let place = staged(&lab, "hangs");
    let (mut other, mut again, mut left) = (None, None, false);
    let (heard, hears) = mpsc::channel();
    steps(&place, 2500, |step| match step {
        "GoBack" => {
            other = Some(lab::open(&place, "stays").spawn().unwrap());
            until("the other one", || lab.trace().len() == 3);
        }
        "Waiting" => {
            // The one in place is known to fail, so it makes way at once and leaves the talking to a helper of its own.
            let mut third = lab::open(&place, "").spawn().unwrap();
            until("the third one", || lab.trace().len() > 3);
            // One that stayed would hang for three times as long.
            let end = Instant::now() + Duration::from_secs(10);
            while !left && Instant::now() < end {
                thread::sleep(Duration::from_millis(50));
                left = third.try_wait().unwrap().is_some();
            }
            drop((third.kill(), third.wait()));
            let (place, heard) = (place.clone(), heard.clone());
            let turn = move || {
                let mut step = |step: &str| heard.send(step.to_string()).unwrap();
                place.turn(&opening(0).program, &mut step).is_some()
            };
            again = Some(thread::spawn(turn));
            let said = hears.recv_timeout(Duration::from_secs(20));
            let mut other = other.take().unwrap();
            drop((other.kill(), other.wait()));
            assert_eq!(said.as_deref(), Ok("Waiting"));
        }
        _ => {}
    });
    assert!(left, "it stayed open: {:?}", lab.trace());
    assert!(!again.unwrap().join().unwrap(), "only the first one goes on");
    assert!(hears.try_recv().is_err(), "it's said once");
    assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Returned, OLD.into()));
    ends_with_old(&lab);
}
#[test]
fn another_one_is_seen_however_it_was_opened() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let program = opening(0).program;
    assert!(!place.open_elsewhere(&program).unwrap());
    for (path, from, name) in [
        ("./Ferry", "Contents/MacOS", "Ferry"),
        ("Contents/MacOS/Ferry", "", "something else"),
        ("../Helpers/../MacOS/Ferry", "Contents/Resources", "-"),
    ] {
        let before = lab.trace().len();
        let mut other = Command::new(path)
            .current_dir(place.app.join(from))
            .arg0(name)
            .args(opening(0).args)
            .env(lab::DOES, "stays")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        until("the other one", || lab.trace().len() > before || other.try_wait().unwrap().is_some());
        let seen = place.open_elsewhere(&program).unwrap();
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(seen, "{path} from {from}, called {name}");
        assert!(!place.open_elsewhere(&program).unwrap(), "it has closed");
    }
}
/// Somebody opens Ferry by hand while the helper is at work. Two of them would be writing to the same things.
#[test]
fn a_second_one_is_never_opened_beside_one_that_is_open() {
    for (how, when, first) in [("works", "Begin", "old"), ("works", "Exchanged", "new"), ("crashes", "Rest", "old")] {
        let lab = Lab::new();
        let place = staged(&lab, how);
        let (mut other, mut count) = (None, 0);
        steps(&place, 30_000, |step| {
            if step == when && other.is_none() {
                let before = lab.trace().len();
                other = Some(lab::open(&place, "stays").spawn().unwrap());
                until("the other one", || lab.trace().len() > before);
                count = lab.trace().len();
            }
        });
        let mut other = other.unwrap();
        let still = other.try_wait().unwrap().is_none();
        drop(other.kill());
        other.wait().unwrap();
        thread::sleep(Duration::from_millis(500));
        let trace = lab.trace();
        assert!(still, "{when}: it closed by itself");
        assert_eq!((trace.len(), trace.last().unwrap().as_str()), (count, first), "{when}: {trace:?}");
    }
}
#[test]
fn it_comes_to_the_front_once_as_it_opens_and_never_after_it_has_closed() {
    for (how, last) in [("works", NEW), ("works and quits", NEW), ("quits", ""), ("crashes", OLD)] {
        let lab = Lab::new();
        let place = staged(&lab, how);
        let (mut front, mut when) = (vec![], None);
        steps(&place, 30_000, |step| {
            if step == "Front" {
                let open = place.open_elsewhere(&opening(0).program).unwrap();
                front.push((about(&place.app, "FerryVersion").unwrap(), open));
                when = Some(Instant::now());
                fs::write(lab.0.join("quit"), "").unwrap();
            }
        });
        let fine = if last.is_empty() { vec![] } else { vec![(last.to_string(), true)] };
        assert_eq!(front, fine, "{how}");
        // You may have gone on to something else by the time it's been open long enough to be trusted.
        let settle = opening(0).settle;
        assert!(how != "works" || when.unwrap().elapsed() >= settle, "it came to the front after it settled");
    }
}
/// The window is there, but that isn't written down yet when Ferry closes. Somebody else is holding the lock here, which
/// is the same as not getting to it in time.
#[test]
fn quitting_just_as_the_window_opens_is_not_held_against_it() {
    let lab = Lab::new();
    let place = staged(&lab, "quits");
    keep(&place, 30_000);
    assert_eq!(place.begin().unwrap(), Found::Fine);
    assert_eq!(place.read().unwrap().tries, 1);
    let held = place.lock(Duration::ZERO).unwrap();
    place.ready().unwrap();
    drop(held);
    place.quit().unwrap();
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.tries), (Phase::Trying, 0));
}
