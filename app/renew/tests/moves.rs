//! You change your mind while an update waits, or move the app. What was waiting goes along or goes away.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Place, take};
use ferry_renewal::{Channel, Phase, Step};
use lab::{Lab, NEW, OLD, key, opening, promise, run, staged, version};
use std::{fs, process::Command, time::Duration};

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
fn keep(place: &Place) {
    let held = place.lock(Duration::from_secs(5)).unwrap();
    place.keep(held, &opening(30_000), &mut |_| {}).unwrap();
}
#[test]
fn a_waiting_edge_goes_when_you_change_to_stable_and_a_waiting_stable_stays() {
    for (version, leaves) in [(NEW, true), ("0.2.0", false)] {
        let lab = Lab::new();
        let (place, _) = lab.pair("works");
        let zip = lab.zip(version, "works");
        place.prepare().unwrap();
        let held = place.lock(Duration::ZERO).unwrap();
        take(&place, &promise(version, &zip, &key(1)), zip.as_slice(), &held).unwrap();
        // Somebody else is busy with it, so it can't be dropped, and saying it was would be wrong.
        assert_eq!(place.follow(Channel::Stable).is_err(), leaves);
        drop(held);
        place.follow(Channel::Edge).unwrap();
        assert!(place.beside().exists(), "Edge takes both");
        place.follow(Channel::Stable).unwrap();
        assert_eq!(place.beside().exists(), !leaves);
        keep(&place);
        assert_eq!(self::version(&place.app), if leaves { OLD } else { version });
    }
}
/// The disk filled up right after they changed places, so the notes still say it's about to happen.
#[test]
fn the_one_kept_to_go_back_to_stays_when_you_change_to_stable() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let mut journal = place.read().unwrap();
    journal.took(Step::Begin);
    place.write(&journal).unwrap();
    place.exchange().unwrap();
    assert_eq!((place.read().unwrap().phase, version(&place.app)), (Phase::Swapping, NEW.into()));
    place.follow(Channel::Stable).unwrap();
    assert_eq!(version(&place.beside()), OLD);
    assert_eq!(place.read().unwrap().phase, Phase::Swapping);
}
/// The app's folder somewhere else on the same disk.
fn moves(lab: &Lab, place: &Place) -> Place {
    let to = lab.0.join("elsewhere");
    fs::create_dir(&to).unwrap();
    fs::rename(&place.app, to.join("My Ferry.app")).unwrap();
    Place::new(&to.join("My Ferry.app")).unwrap()
}
#[test]
fn what_was_waiting_comes_along_when_the_app_is_moved() {
    let lab = Lab::new();
    let (place, note) = (staged(&lab, "works"), lab.0.join("home/note"));
    place.follow_app(&note).unwrap();
    let now = moves(&lab, &place);
    now.follow_app(&note).unwrap();
    assert!(!place.dir.exists(), "a hidden folder was left behind");
    assert_eq!(now.read().unwrap().phase, Phase::Staged);
    keep(&now);
    assert_eq!((now.read().unwrap().phase, version(&now.app)), (Phase::Good, NEW.into()));
    // And again, now that what's beside it is the old one.
    let last = Place::new(&lab.0.join("Ferry.app")).unwrap();
    now.follow_app(&note).unwrap();
    fs::rename(&now.app, &last.app).unwrap();
    last.follow_app(&note).unwrap();
    assert_eq!((now.dir.exists(), version(&last.beside())), (false, OLD.into()));
}
#[test]
fn a_folder_that_is_not_this_apps_to_move_stays_where_it_is() {
    // The app was copied, and the first one still wants its folder.
    let lab = Lab::new();
    let (place, note) = (staged(&lab, "works"), lab.0.join("note"));
    place.follow_app(&note).unwrap();
    let copy = Place::new(&lab.0.join("Copy.app")).unwrap();
    run(Command::new("/usr/bin/ditto").arg(&place.app).arg(&copy.app));
    copy.follow_app(&note).unwrap();
    assert!(place.beside().exists() && !copy.dir.exists());
    // It tells of another app.
    fs::remove_dir_all(&copy.app).unwrap();
    lab::app(&copy.app, "0.3.0", "works");
    fs::remove_dir_all(&place.app).unwrap();
    copy.follow_app(&note).unwrap();
    assert!(place.beside().exists() && !copy.dir.exists());
    // The note leads through a link, or nowhere sensible.
    let lab = Lab::new();
    let (place, note) = (staged(&lab, "works"), lab.0.join("note"));
    place.follow_app(&note).unwrap();
    let now = moves(&lab, &place);
    fs::rename(&place.dir, lab.0.join("real")).unwrap();
    std::os::unix::fs::symlink(lab.0.join("real"), &place.dir).unwrap();
    now.follow_app(&note).unwrap();
    assert!(lab.0.join("real/other").exists() && !now.dir.exists());
    for odd in ["", "/", "Ferry.app", "/../../Ferry.app", "\0.app", &"/x".repeat(90_000)] {
        fs::write(&note, odd).unwrap();
        now.follow_app(&note).unwrap();
    }
    assert!(lab.0.join("real/other").exists() && !now.dir.exists());
}
#[test]
fn one_that_cannot_come_along_is_cleared_away() {
    let lab = Lab::new();
    let (place, note) = (staged(&lab, "works"), lab.0.join("note"));
    place.follow_app(&note).unwrap();
    let now = moves(&lab, &place);
    now.prepare().unwrap();
    now.follow_app(&note).unwrap();
    assert!(!place.dir.exists() && now.dir.exists());
}
