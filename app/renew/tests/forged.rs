//! Another program changes the app that waits so that it passes for the one the publisher signed a note about. The note and
//! the key are real. It still never goes in, and neither does something that isn't an app at all.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Place, seal};
use ferry_renewal::Phase;
use lab::{Lab, NEW, OLD, damage, ends_with_old, keep, open, run, staged, steps, until, version};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command, thread, time::Duration};

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
/// Neither Restart nor the helper lets it in, and the old one still opens.
fn never(what: &str, spoil: impl Fn(&Lab, &Place)) {
    for pressed in [true, false] {
        let lab = Lab::new();
        let place = staged(&lab, "works");
        spoil(&lab, &place);
        if pressed {
            open(&place, "asks").status().unwrap();
            // If a helper was started, this waits for it.
            thread::sleep(Duration::from_secs(1));
            drop(place.lock(Duration::from_secs(20)).unwrap());
            assert_ne!(lab.trace()[1], "Ok(Bool(true))", "{what}: it was offered");
        } else {
            keep(&place, 30_000);
            ends_with_old(&lab);
        }
        assert!(!lab.trace().contains(&"new".to_string()), "{what}: it ran");
        assert_eq!(version(&place.app), OLD, "{what}: it went in");
        assert!(fs::symlink_metadata(&place.app).unwrap().is_dir(), "{what}");
    }
}
fn sign(at: &Path) {
    run(Command::new("/usr/bin/codesign").args(["-fs", "-"]).arg(at));
}
/// An app whose program is named so that Apple's tool, which prints that name first and just as it is, seems to say this.
fn forge(at: &Path, called: &str, print: &str) {
    fs::remove_dir_all(at).unwrap();
    lab::app(at, called, "works and quits");
    let name = format!("z\nCDHash={print}\nIdentifier=org.example.renew\nTeamIdentifier=not set");
    let inside = at.join("Contents");
    fs::copy(inside.join("MacOS/Ferry"), inside.join("MacOS").join(&name)).unwrap();
    let list = fs::read_to_string(inside.join("Info.plist")).unwrap();
    let list = list.replace("<string>Ferry</string>", &format!("<string>{name}</string>"));
    fs::write(inside.join("Info.plist"), list).unwrap();
    sign(&inside.join("MacOS/Ferry"));
    sign(at);
}
#[test]
fn a_program_never_vouches_for_itself_with_its_name() {
    never("a name with lines in it", |_, place| {
        let print = seal(&place.beside()).unwrap().print;
        forge(&place.beside(), NEW, &print);
    });
}
#[test]
fn nor_does_one_in_place_of_the_old_one() {
    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    let print = seal(&place.app).unwrap().print;
    let steps = steps(&place, 30_000, |step| {
        if step == "GoBack" {
            forge(&place.beside(), OLD, &print);
        }
    });
    assert!(steps.contains(&"Stuck".to_string()), "{steps:?}");
    assert_eq!((version(&place.app).as_str(), lab.trace()), (NEW, vec!["new".to_string(); 2]), "{steps:?}");
}
/// A program can be made for two kinds of computer at once, and each half has a signature of its own.
#[test]
fn a_second_half_nobody_promised_is_noticed() {
    never("another half", |lab, place| {
        let (two, name) = (lab.0.join("two/Ferry.app"), "Contents/MacOS/Ferry");
        fs::create_dir(lab.0.join("two")).unwrap();
        run(Command::new("/usr/bin/ditto").arg(place.beside()).arg(&two));
        let other = if cfg!(target_arch = "aarch64") { "x86_64" } else { "arm64e" };
        run(Command::new("/usr/bin/lipo").args(["/usr/bin/true", "-thin", other, "-output"]).arg(two.join(name)));
        sign(&two);
        let (mine, both) = (place.beside().join(name), lab.0.join("both"));
        run(Command::new("/usr/bin/lipo").arg("-create").arg(&mine).arg(two.join(name)).arg("-output").arg(&both));
        fs::copy(both, mine).unwrap();
        run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(place.beside()));
    });
}
/// A link leads to the right app now, and to another one as soon as nobody's looking.
#[test]
fn a_link_is_never_taken_for_an_app() {
    never("a link to the right one", |lab, place| {
        let real = lab.0.join("Elsewhere.app");
        fs::rename(place.beside(), &real).unwrap();
        symlink(real, place.beside()).unwrap();
    });
}
#[test]
fn a_link_is_never_taken_for_the_old_one_either() {
    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    let steps = steps(&place, 30_000, |step| {
        if step == "GoBack" {
            let real = lab.0.join("Elsewhere.app");
            fs::rename(place.beside(), &real).unwrap();
            symlink(real, place.beside()).unwrap();
        }
    });
    assert!(steps.contains(&"Stuck".to_string()), "{steps:?}");
    assert!(fs::symlink_metadata(&place.app).unwrap().is_dir());
    assert_eq!((version(&place.app).as_str(), lab.trace()), (NEW, vec!["new".to_string(); 2]));
}
/// Ferry itself was opened through a link. Changing that for an app would leave the real one where it is.
#[test]
fn nothing_takes_the_place_of_a_link() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let real = lab.0.join("Elsewhere.app");
    fs::rename(&place.app, &real).unwrap();
    symlink(&real, &place.app).unwrap();
    assert!(place.stuck().is_some());
    keep(&place, 30_000);
    ends_with_old(&lab);
    assert!(fs::symlink_metadata(&place.app).unwrap().is_symlink());
    assert_eq!(version(&real), OLD);
}
/// Ferry gives a copy that's closing a few seconds. That's long enough to put something else there.
#[test]
fn one_that_is_replaced_while_another_closes_never_goes_in() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    lab::app(&lab.0.join("Stranger.app"), NEW, "works and quits");
    let mut closing = None;
    let _steps = steps(&place, 30_000, |step| {
        if step != "Exchange" || closing.is_some() {
            return;
        }
        let mut other = open(&place, "stays").spawn().unwrap();
        until("the other one", || !lab.trace().is_empty());
        let (beside, stranger) = (place.beside(), lab.0.join("Stranger.app"));
        closing = Some(thread::spawn(move || {
            thread::sleep(Duration::from_millis(1500));
            fs::remove_dir_all(&beside).unwrap();
            fs::rename(stranger, beside).unwrap();
            other.kill().unwrap();
            other.wait().unwrap();
        }));
    });
    closing.unwrap().join().unwrap();
    until("the old one again", || lab.trace().len() > 1);
    assert_eq!((version(&place.app).as_str(), lab.trace()), (OLD, vec!["old".to_string(); 2]));
}
/// The last moment there is: it has just gone in, and nobody has opened it yet.
#[test]
fn one_that_is_not_right_once_it_is_in_goes_out_again_unopened() {
    let lab = Lab::new();
    let place = staged(&lab, "works");
    let all = steps(&place, 30_000, |step| {
        if step == "Exchanged" {
            damage(&place.app);
        }
    });
    ends_with_old(&lab);
    assert_eq!((version(&place.app).as_str(), lab.trace()), (OLD, vec!["old".to_string()]), "{all:?}");
    assert!(!place.beside().exists());

    let lab = Lab::new();
    let place = staged(&lab, "crashes");
    let all = steps(&place, 30_000, |step| {
        if step == "Exchanged" && place.read().unwrap().phase == Phase::Returning {
            damage(&place.app);
        }
    });
    assert!(all.contains(&"Stuck".to_string()), "{all:?}");
    assert_eq!((version(&place.app).as_str(), lab.trace()), (NEW, vec!["new".to_string(); 2]));
}
