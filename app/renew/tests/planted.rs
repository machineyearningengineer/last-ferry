//! Another program puts an app where updates wait, and notes that say it was checked. It's never opened, whatever they say.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_core::SecretKey;
use ferry_renew::{Opening, Place, seal};
use ferry_renewal::{Channel, MOST_TRIES, Phase};
use lab::{Lab, NEW, OLD, about_app, key, open, opening, staged, until, version};
use std::{fs, path::Path, time::Duration};

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
/// Ferry with this key, or none, and another app beside it with notes that say it's an update that was checked.
fn planted(lab: &Lab, mine: Option<&SecretKey>, version: &str) -> Place {
    let place = Place::new(&lab.0.join("Ferry.app")).unwrap();
    lab::app_with(&place.app, OLD, "works", mine);
    place.prepare().unwrap();
    lab::app_with(&place.beside(), version, "works", mine);
    notes(&place, [(&place.app, OLD), (&place.beside(), version)], Phase::Staged, 0);
    place
}
fn notes(place: &Place, [from, to]: [(&Path, &str); 2], phase: Phase, tries: u8) {
    let print = |app: &Path| seal(app).unwrap().print;
    let (from, to) = ((print(from.0), from.1), (print(to.0), to.1));
    let phase = format!("{phase:?}").to_lowercase();
    let raw = format!(
        r#"{{"v":1,"from":["{}","{}"],"to":["{}","{}"],"phase":"{phase}","tries":{tries},"told":false,"failed":[]}}"#,
        from.0, from.1, to.0, to.1
    );
    fs::write(place.dir.join("journal.json"), raw).unwrap();
}
/// A note about the app that's waiting, as the owner of this key would sign it.
fn signed(place: &Place, version: &str, by: &SecretKey) {
    let print = seal(&place.beside()).unwrap().print;
    fs::write(place.dir.join("build.json"), about_app(version, print, b"a zip", by).raw).unwrap();
}
/// Whether it was offered to somebody who pressed Restart, or else whether the helper let it in and opened it.
fn went(pressed: bool, version: &str, mine: Option<&SecretKey>, spoil: impl Fn(&Lab, &Place)) -> bool {
    let lab = Lab::new();
    lab.choose("edge");
    let place = planted(&lab, mine, version);
    spoil(&lab, &place);
    let before = seal(&place.app);
    if pressed {
        open(&place, "asks").status().unwrap();
        // If a helper was started, this waits for it.
        std::thread::sleep(Duration::from_secs(1));
    }
    let held = place.lock(Duration::from_secs(20)).unwrap();
    if pressed {
        return lab.trace().get(1).unwrap() == "Ok(Bool(true))";
    }
    let channel = fs::read_to_string(lab.0.join("own.channel")).ok().and_then(|it| Channel::read(&it));
    place.keep(held, &Opening { channel, ..opening(30_000) }, &mut |_| {}).unwrap();
    let ran = lab.trace().contains(&"new".to_string());
    assert_eq!(ran, seal(&place.app) != before, "{:?}", lab.trace());
    ran
}
/// Neither Restart nor the helper lets it in.
fn never(what: &str, version: &str, mine: Option<&SecretKey>, spoil: impl Fn(&Lab, &Place)) {
    assert!(!went(true, version, mine, &spoil), "{what}: it was offered");
    assert!(!went(false, version, mine, &spoil), "{what}: it went in");
}
/// Without this, the others could be refused for some reason of their own.
#[test]
fn one_with_everything_right_goes_in() {
    for pressed in [true, false] {
        assert!(went(pressed, NEW, Some(&key(1)), |_, place| signed(place, NEW, &key(1))), "{pressed}");
    }
}
#[test]
fn an_app_with_no_key_takes_nothing() {
    never("no key, no note", NEW, None, |_, _| {});
    never("no key", NEW, None, |_, place| signed(place, NEW, &key(1)));
}
#[test]
fn an_app_with_a_key_takes_nothing_without_its_owners_note() {
    never("no note", NEW, Some(&key(1)), |_, _| {});
    never("somebody else's", NEW, Some(&key(1)), |_, place| signed(place, NEW, &key(3)));
}
#[test]
fn an_older_one_never_goes_in() {
    for old in ["0.0.1", "0.1.0-edge.202612010100.g0000000"] {
        never("older", old, Some(&key(1)), |_, place| signed(place, old, &key(1)));
    }
}
#[test]
fn a_note_lets_in_only_the_app_it_is_about() {
    let plant = |place: &Place, version: &str, how: &str, by: &SecretKey| {
        signed(place, NEW, &key(1));
        lab::app_with(&place.beside(), version, how, Some(by));
        notes(place, [(&place.app, OLD), (&place.beside(), version)], Phase::Staged, 0);
    };
    never("another app", NEW, Some(&key(1)), |_, place| plant(place, NEW, "works and quits", &key(1)));
    never("another version", "0.2.0", Some(&key(1)), |_, place| signed(place, NEW, &key(1)));
    // It would answer to somebody else from then on.
    never("another key inside", NEW, Some(&key(1)), |_, place| {
        plant(place, NEW, "works", &key(3));
        signed(place, NEW, &key(1));
    });
    // The app's own signature covers the helper only by name and print, so this takes a look inside.
    never("another helper inside", NEW, Some(&key(1)), |_, place| {
        signed(place, NEW, &key(1));
        fs::copy("/usr/bin/true", place.beside().join("Contents/Helpers/ferry-keeper")).unwrap();
    });
}
#[test]
fn one_from_a_channel_you_did_not_choose_never_goes_in() {
    for other in ["stable", "", "nonsense"] {
        never("another channel", NEW, Some(&key(1)), |lab, place| {
            signed(place, NEW, &key(1));
            lab.choose(other);
        });
    }
}
/// You've said yes, and Ferry is still closing.
#[test]
fn one_that_is_replaced_after_restart_never_runs() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let mut old = open(&place, "asks twice").spawn().unwrap();
    until("the helper", || lab.trace().len() > 2);
    assert_eq!(lab.trace()[1], "Ok(Bool(true))");
    fs::remove_dir_all(place.beside()).unwrap();
    lab::app(&place.beside(), NEW, "dies");
    notes(&place, [(&place.app, OLD), (&place.beside(), NEW)], Phase::Staged, 0);
    old.wait().unwrap();
    until("the old one again", || lab.trace().len() > 4);
    assert_eq!((lab.trace()[4].as_str(), version(&place.app).as_str()), ("old", OLD));
}
/// The one in place is made out to be a new version that failed, and the planted one the old one to go back to.
#[test]
fn going_back_never_leads_to_a_stranger() {
    for (phase, tries) in [(Phase::Returning, MOST_TRIES), (Phase::Trying, MOST_TRIES)] {
        let lab = Lab::new();
        let place = planted(&lab, Some(&key(1)), NEW);
        notes(&place, [(&place.beside(), NEW), (&place.app, OLD)], phase, tries);
        let before = seal(&place.app);
        // Opened by hand first, as anybody would. Then its helper.
        open(&place, "").status().unwrap();
        let held = place.lock(Duration::from_secs(20)).unwrap();
        place.keep(held, &opening(30_000), &mut |_| {}).unwrap();
        assert_eq!(seal(&place.app), before, "{phase:?}: it went in");
        assert!(!lab.trace().contains(&"new".to_string()), "{phase:?}: it ran");
    }
}
