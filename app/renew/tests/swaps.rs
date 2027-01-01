//! Real bundles, real signatures, real programs. What can go wrong on the way from one Ferry to the next, one at a time.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Found, Place, about, take, whole};
use ferry_renewal::{MOST_TRIES, Phase};
use lab::{Lab, NEW, OLD, key, opening, promise};
use std::{
    env,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const KILL: &str = "FERRY_RENEW_KILL";

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
/// Nor is this. It's the helper, and it's killed just as it gets to one step.
#[test]
fn a_helper() {
    let Ok(at) = env::var(KILL) else { return };
    let (app, when) = at.split_once('|').unwrap();
    let (mut left, place) = (when.parse::<u32>().unwrap(), Place::new(Path::new(app)).unwrap());
    let _held = place.lock(Duration::from_secs(5)).unwrap();
    let mut die = |_: &str| {
        if left == 0 {
            // SIGKILL can't be caught, so nothing gets to tidy up.
            Command::new("/bin/kill").args(["-9", &std::process::id().to_string()]).status().unwrap();
        }
        left = left.saturating_sub(1);
    };
    place.keep(&opening(8000), &mut die).unwrap();
}
fn staged(lab: &Lab, how: &str) -> Place {
    let (place, zip) = lab.pair(how);
    place.prepare().unwrap();
    take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &place.lock(Duration::ZERO).unwrap()).unwrap();
    place
}
fn keep(place: &Place, patience: u64) {
    let _held = place.lock(Duration::from_secs(5)).unwrap();
    place.keep(&opening(patience), &mut |_| {}).unwrap();
}
fn version(app: &Path) -> String {
    assert!(whole(app), "{} isn't whole", app.display());
    about(app, "FerryVersion").unwrap()
}
fn back(lab: &Lab, place: &Place) {
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.news()), (Phase::Returned, Some(NEW)));
    assert_eq!(journal.failed, [NEW]);
    assert_eq!(version(&place.app), OLD);
    let trace = lab.trace();
    assert_eq!(trace.iter().filter(|who| *who == "new").count(), usize::from(MOST_TRIES), "{trace:?}");
}
/// The old one's line can take a moment to be written after it's opened.
fn ends_with_old(lab: &Lab) {
    assert!((0..100).any(|_| {
        thread::sleep(Duration::from_millis(50));
        lab.trace().last().is_some_and(|who| who == "old")
    }));
}

#[test]
fn a_new_one_that_starts_stays_and_the_old_one_is_kept() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    assert_eq!(version(&place.app), OLD, "nothing changes until the app has closed");
    keep(&place, 8000);
    assert_eq!(place.read().unwrap().phase, Phase::Good);
    assert_eq!([version(&place.app), version(&place.beside())], [NEW, OLD]);
    assert_eq!(lab.trace(), ["new"]);
}
#[test]
fn one_that_crashes_as_it_opens_is_tried_twice_and_taken_back() {
    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    keep(&place, 8000);
    back(&lab, &place);
    ends_with_old(&lab);
}
#[test]
fn one_that_hangs_is_closed_and_taken_back() {
    let lab = Lab::new();
    let place = staged(&lab, "hangs");
    keep(&place, 2500);
    back(&lab, &place);
    ends_with_old(&lab);
}
#[test]
fn one_that_dies_just_after_its_window_opens_is_taken_back() {
    let lab = Lab::new();
    let place = staged(&lab, "dies");
    keep(&place, 8000);
    back(&lab, &place);
    ends_with_old(&lab);
}
#[test]
fn quitting_before_the_window_opens_is_not_held_against_it() {
    let lab = Lab::new();
    let place = staged(&lab, "quits");
    keep(&place, 8000);
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.tries, journal.failed.len()), (Phase::Trying, 0, 0));
    assert_eq!(version(&place.app), NEW);
}
/// Somebody opens the app by hand after a crash, as often as it takes, and the app does what Ferry does.
fn by_hand(place: &Place) {
    for _ in 0..4 {
        let program = place.app.join("Contents/MacOS/Ferry");
        let how = Command::new(program).args(opening(0).args).stdout(Stdio::null()).stderr(Stdio::null()).status();
        // An app that dies before any of its own code runs can't ask for help. This one stands in for that code.
        if !how.unwrap().success() && place.begin().unwrap() == Found::Fine {
            continue;
        }
        if matches!(place.read().unwrap().phase, Phase::Good | Phase::Returned | Phase::Staged) {
            return;
        }
        keep(place, 8000);
    }
}
/// False, if it was over before it got that far.
fn killed(how: &str, when: usize) -> bool {
    let lab = Lab::new();
    let place = staged(&lab, how);
    let helper = Command::new(env::current_exe().unwrap())
        .args(["a_helper", "--exact"])
        .env(KILL, format!("{}|{when}", place.app.display()))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    // Whatever step it was, a whole app is where the app should be.
    version(&place.app);
    if helper.signal() != Some(9) {
        assert!(helper.success());
        return false;
    }
    by_hand(&place);
    if place.read().unwrap().phase == Phase::Staged {
        assert_eq!(version(&place.app), OLD, "killed before anything moved");
        keep(&place, 8000);
    }
    let (journal, now) = (place.read().unwrap(), version(&place.app));
    let fine = if how == "works" { (Phase::Good, NEW) } else { (Phase::Returned, OLD) };
    assert_eq!((journal.phase, now.as_str()), fine, "killed at step {when}: {:?}", lab.trace());
    true
}
fn killed_everywhere(how: &str) -> usize {
    let mut kills = 0;
    for four in 0..10 {
        let some = thread::scope(|all| {
            let some: Vec<_> = (0..4).map(|n| all.spawn(move || killed(how, four * 4 + n))).collect();
            some.into_iter().map(|one| one.join().unwrap()).filter(|killed| *killed).count()
        });
        kills += some;
        if some < 4 {
            return kills;
        }
    }
    panic!("it never ends");
}
#[test]
fn killed_at_any_step_a_good_one_still_arrives() {
    // Begin, Exchange, Exchanged, Try, Opening.
    assert_eq!(killed_everywhere("works"), 5);
}
#[test]
fn killed_at_any_step_a_bad_one_still_goes_back() {
    // The same, then Try, Opening, GoBack, Exchange, Exchanged, Rest.
    assert_eq!(killed_everywhere("crashes"), 11);
}
