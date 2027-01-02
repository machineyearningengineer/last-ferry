//! Real bundles, real signatures, real programs. What can go wrong on the way from one Ferry to the next, one at a time.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Found, Place, take};
use ferry_renewal::{MOST_TRIES, Phase};
use lab::{Lab, NEW, OLD, damage, ends_with_old, keep, key, opening, promise, staged, steps, version};
use std::{
    env, fs,
    os::unix::{fs::PermissionsExt, process::ExitStatusExt},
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
    let held = place.lock(Duration::from_secs(5)).unwrap();
    let mut die = |_: &str| {
        if left == 0 {
            // SIGKILL can't be caught, so nothing gets to tidy up.
            Command::new("/bin/kill").args(["-9", &std::process::id().to_string()]).status().unwrap();
        }
        left = left.saturating_sub(1);
    };
    place.keep(held, &opening(30_000), &mut die).unwrap();
}
fn back(lab: &Lab, place: &Place) {
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.news()), (Phase::Returned, Some(NEW)));
    assert_eq!(journal.failed, [NEW]);
    assert_eq!(version(&place.app), OLD);
    let trace = lab.trace();
    assert_eq!(trace.iter().filter(|who| *who == "new").count(), usize::from(MOST_TRIES), "{trace:?}");
}
#[test]
fn a_new_one_that_starts_stays_and_the_old_one_is_kept() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    assert_eq!(version(&place.app), OLD, "nothing changes until the app has closed");
    keep(&place, 30_000);
    assert_eq!(place.read().unwrap().phase, Phase::Good);
    assert_eq!([version(&place.app), version(&place.beside())], [NEW, OLD]);
    assert_eq!(lab.trace(), ["new"]);
}
#[test]
fn one_that_crashes_as_it_opens_is_tried_twice_and_taken_back() {
    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    keep(&place, 30_000);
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
    keep(&place, 30_000);
    back(&lab, &place);
    ends_with_old(&lab);
}
#[test]
fn quitting_before_the_window_opens_is_not_held_against_it() {
    let lab = Lab::new();
    let place = staged(&lab, "quits");
    keep(&place, 30_000);
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.tries, journal.failed.len()), (Phase::Trying, 0, 0));
    assert_eq!(version(&place.app), NEW);
}
#[test]
fn quitting_early_is_never_held_against_it_even_without_a_helper() {
    let lab = Lab::new();
    let place = staged(&lab, "quits");
    keep(&place, 30_000);
    for _ in 0..4 {
        assert!(lab::open(&place, "").status().unwrap().success());
    }
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.tries), (Phase::Trying, 0), "{:?}", lab.trace());
    assert_eq!((version(&place.app).as_str(), lab.trace()), (NEW, vec!["new".to_string(); 5]));
}
#[test]
fn turning_the_mac_off_before_it_says_a_word_is_not_held_against_it() {
    let lab = Lab::new();
    let place = staged(&lab, "is asked to stop");
    keep(&place, 30_000);
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.tries, journal.failed.len()), (Phase::Trying, 0, 0));
    assert_eq!(lab.trace(), ["new"]);
}
#[test]
fn what_somebody_else_said_before_does_not_count() {
    let lab = Lab::new();
    let place = staged(&lab, "hangs as somebody who worked");
    keep(&place, 2500);
    back(&lab, &place);
}
#[test]
fn one_that_was_damaged_while_it_waited_can_be_fetched_again() {
    for by_hand in [false, true] {
        let lab = Lab::new();
        let place = staged(&lab, "works");
        let mut journal = place.read().unwrap();
        journal.failed.push("0.0.1".into());
        place.write(&journal).unwrap();
        damage(&place.beside());
        if by_hand {
            lab::open(&place, "asks").status().unwrap();
            assert!(lab.trace().last().unwrap().contains("damaged"), "{:?}", lab.trace());
        } else {
            keep(&place, 30_000);
        }
        let journal = place.read().unwrap();
        assert_eq!(
            (journal.phase, journal.news(), journal.failed.clone()),
            (Phase::Returned, None, vec!["0.0.1".into()])
        );
        assert_eq!((version(&place.app).as_str(), place.beside().exists()), (OLD, false));
        let zip = lab.zip(NEW, "works");
        let held = place.lock(Duration::from_secs(5)).unwrap();
        take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &held).unwrap();
        drop(held);
        keep(&place, 30_000);
        assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Good, NEW.into()));
    }
}
/// Nothing in a locked folder can be changed, as on a disk that's full.
#[test]
fn one_that_was_damaged_and_cannot_be_cleared_away_still_opens_the_old_one() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    damage(&place.beside());
    let locked = |yes| {
        let mode = if yes { 0o500 } else { 0o700 };
        fs::set_permissions(&place.dir, fs::Permissions::from_mode(mode)).unwrap();
    };
    locked(true);
    // It's the same the next time, and it never goes in.
    for n in 1..=2 {
        let held = place.lock(Duration::from_secs(20)).unwrap();
        let done = place.keep(held, &opening(30_000), &mut |_| {});
        locked(n == 1);
        done.unwrap();
        assert_eq!((version(&place.app).as_str(), lab.trace()), (OLD, vec!["old".to_string(); n]));
    }
    keep(&place, 30_000);
    assert_eq!((place.read().unwrap().phase, place.beside().exists()), (Phase::Returned, false));
}
#[test]
fn a_damaged_old_one_is_not_put_back_and_that_is_said() {
    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    let steps = steps(&place, 30_000, |step| {
        if step == "GoBack" {
            damage(&place.beside());
        }
    });
    assert_eq!(steps.iter().filter(|step| *step == "Stuck").count(), 1, "{steps:?}");
    let journal = place.read().unwrap();
    assert_eq!((journal.phase, journal.news(), journal.failed.clone()), (Phase::Returned, None, vec![NEW.into()]));
    assert_eq!((version(&place.app).as_str(), lab.trace()), (NEW, vec!["new".to_string(); 2]));
    // Opening it by hand is still yours to try. It doesn't close itself for an old one that can't come.
    assert_eq!(place.begin().unwrap(), Found::Fine);
}
/// Somebody opens the app by hand after a crash, as often as it takes, and the app does what Ferry does.
fn by_hand(place: &Place) {
    for _ in 0..4 {
        let how = lab::open(place, "").status();
        // An app that dies before any of its own code runs can't ask for help. This one stands in for that code.
        if !how.unwrap().success() && place.begin().unwrap() == Found::Fine {
            continue;
        }
        if matches!(place.read().unwrap().phase, Phase::Good | Phase::Returned | Phase::Staged) {
            return;
        }
        keep(place, 30_000);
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
        keep(&place, 30_000);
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
    // Begin, Exchange, Exchanged, Try, Opening, Front.
    assert_eq!(killed_everywhere("works"), 6);
}
#[test]
fn killed_at_any_step_a_bad_one_still_goes_back() {
    // The same, then Try, Opening, GoBack, Exchange, Exchanged, Rest, Front.
    assert_eq!(killed_everywhere("crashes"), 12);
}
