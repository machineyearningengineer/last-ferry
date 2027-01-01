//! Real bundles, real signatures, real programs. What can go wrong on the way from one Ferry to the next, one at a time.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Found, Place, about, take, whole};
use ferry_renewal::{MOST_TRIES, Phase};
use lab::{Lab, NEW, OLD, key, opening, promise};
use std::{
    env, fs,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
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
fn staged(lab: &Lab, how: &str) -> Place {
    let (place, zip) = lab.pair(how);
    place.prepare().unwrap();
    take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &place.lock(Duration::ZERO).unwrap()).unwrap();
    place
}
fn keep(place: &Place, patience: u64) {
    steps(place, patience, |_| {});
}
/// The same, and what it did on the way.
fn steps(place: &Place, patience: u64, mut see: impl FnMut(&str)) -> Vec<String> {
    let mut all = vec![];
    let held = place.lock(Duration::from_secs(5)).unwrap();
    let mut step = |step: &str| {
        all.push(step.to_string());
        see(step);
    };
    place.keep(held, &opening(patience), &mut step).unwrap();
    all
}
fn until(what: &str, yes: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(90);
    while !yes() {
        assert!(Instant::now() < end, "waited too long for {what}");
        thread::sleep(Duration::from_millis(50));
    }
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
/// Changes one file, as a bad disk or a stray program might.
fn damage(app: &Path) {
    fs::write(app.join("Contents/Resources/how"), "something else").unwrap();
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
            }
        });
        let fine = if last.is_empty() { vec![] } else { vec![(last.to_string(), true)] };
        assert_eq!(front, fine, "{how}");
        // You may have gone on to something else by the time it's been open long enough to be trusted.
        let settle = opening(0).settle;
        assert!(how != "works" || when.unwrap().elapsed() >= settle, "it came to the front after it settled");
    }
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
