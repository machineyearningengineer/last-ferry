//! The one rule, by every way there is to get to it: a chapter goes public only if this review showed it switched on.
use super::{Desk, page, stop};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

/// Whether anything in this folder is the chapter called Hidden: its title, or one of its pages.
fn holds(at: &Path, pages: &[u8]) -> bool {
    fs::read_dir(at).into_iter().flatten().any(|e| {
        let at = e.unwrap().path();
        if at.is_dir() {
            return holds(&at, pages);
        }
        let raw = fs::read(&at).unwrap();
        raw.windows(6).any(|some| some == b"Hidden") || pages.iter().any(|n| raw == page(*n))
    })
}
/// A comic with one chapter to publish, and one to leave out.
fn two(name: &str) -> Desk {
    let desk = Desk::new(name).named();
    desk.0.put("Low Tide/1.cbz", 1);
    desk.0.put("Low Tide/Hidden.cbz", 2);
    desk
}
impl Desk {
    fn row(&self, comic: &str) -> Value {
        let seen = self.look(comic);
        let all = seen["chapters"].as_array().unwrap();
        all.iter().find(|one| one["title"].as_str().unwrap().contains("Hidden")).unwrap().clone()
    }
    fn leave(&self, more: Value) -> Result<Value, String> {
        let mut told = json!({ "leave": self.row("Low Tide")["line"] });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.publish_as("Low Tide", told)
    }
    fn is(&self, comic: &str, state: &str) {
        assert_eq!(self.row(comic)["state"], state);
    }
}

#[test]
fn a_chapter_left_out_stays_out_whatever_happens_to_it() {
    let desk = two("routes-changed");
    desk.leave(json!({})).unwrap();
    let comics = desk.0.0.join("comics");
    let (one, other) = (comics.join("Low Tide/Hidden.cbz"), comics.join("Low Tide/Hidden too.cbz"));
    let still = |how: &str, comic: &str| {
        assert_eq!(desk.row(comic)["state"], "left", "{how}");
        desk.publish(comic).unwrap();
        assert!(!holds(&desk.out(), &[2, 3, 4, 5]), "{how}");
    };
    still("the next time", "Low Tide");
    desk.0.put("Low Tide/Hidden.cbz", 3);
    still("edited", "Low Tide");
    desk.0.put("Low Tide/Hidden.cbz", 4);
    still("edited again", "Low Tide");
    fs::rename(&one, &other).unwrap();
    still("its file renamed", "Low Tide");
    desk.publish_as("Low Tide", json!({ "lang": "pt" })).unwrap();
    still("signed again", "Low Tide");
    desk.0.put("Low Tide/Hidden too.cbz", 5);
    still("edited once it was renamed and signed again", "Low Tide");
    fs::copy(&other, &one).unwrap();
    still("with a copy beside it", "Low Tide");
    fs::remove_file(&one).unwrap();
    fs::rename(comics.join("Low Tide"), comics.join("High Tide")).unwrap();
    still("the comic renamed", "High Tide");
    // Until it's switched on, and then it isn't remembered any more.
    desk.publish_as("High Tide", json!({ "leave": "" })).unwrap();
    assert!(holds(&desk.out(), &[5]));
    desk.0.put("High Tide/Hidden too.cbz", 6);
    desk.is("High Tide", "changed");
}

#[test]
fn what_you_switch_off_is_remembered_before_you_publish() {
    let desk = two("routes-looked");
    let id = desk.0.series()["Low Tide"].clone();
    let look = |more: Value| {
        let mut told = json!({ "series": id, "to": desk.out() });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        desk.0.ask("publish", told).unwrap()
    };
    let hidden = desk.row("Low Tide")["line"].clone();
    look(json!({ "leave": hidden }));
    desk.is("Low Tide", "left");
    // Another comic has its own, and choosing there changes nothing here.
    desk.0.put("Night Boat/1.cbz", 7);
    desk.publish_as("Night Boat", json!({ "leave": "" })).unwrap();
    desk.0.put("Low Tide/Hidden.cbz", 3);
    desk.publish("Low Tide").unwrap();
    assert!(!holds(&desk.out(), &[2, 3]));
    look(json!({ "leave": "" }));
    desk.is("Low Tide", "new");
}

#[test]
fn a_changed_chapter_can_be_left_as_it_was() {
    let desk = two("routes-older");
    desk.publish("Low Tide").unwrap();
    desk.0.put("Low Tide/Hidden.cbz", 3);
    desk.is("Low Tide", "changed");
    for by in ["line", "same"] {
        let leave = desk.row("Low Tide")[by].clone();
        let done = desk.publish_as("Low Tide", json!({ "leave": leave })).unwrap();
        assert_eq!((&done["added"], &done["chapters"]), (&json!(0), &json!(2)), "{by}");
        assert!(desk.at(&page(2)).exists() && !desk.at(&page(3)).exists());
        let row = desk.row("Low Tide");
        assert_eq!((&row["state"], &row["out"]), (&json!("left"), &json!(true)));
        // Switched on and off again, so the second time starts from nothing.
        fs::remove_file(desk.0.0.join("home/published.json")).unwrap();
    }
    assert_eq!(desk.publish_as("Low Tide", json!({ "leave": "" })).unwrap()["added"], 1);
    assert!(desk.at(&page(3)).exists());
}

#[test]
fn stopped_anywhere_the_next_try_still_leaves_it_out() {
    let (before, after) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let whole = two("routes-stop");
    let all = stop::count(|| whole.publish("Low Tide").unwrap());
    stop::everywhere(all, |n| {
        let desk = two(&format!("routes-stop-{n}"));
        // It was on, and then it was stopped. Now it's off, and that's stopped too.
        assert_eq!(stop::after(n, || desk.publish("Low Tide")).is_ok(), n == all);
        if desk.row("Low Tide")["state"] == "published" {
            // Its notice had gone out already, and the review says so.
            after.fetch_add(1, Ordering::Relaxed);
            return;
        }
        before.fetch_add(1, Ordering::Relaxed);
        let _ = stop::after(n, || desk.leave(json!({})));
        desk.leave(json!({})).unwrap();
        assert!(!holds(&desk.out(), &[2]), "stopped at {n}");
    });
    let (before, after) = (before.into_inner(), after.into_inner());
    assert!(before > 10 && after > 1, "{before} before the notice and {after} after");
}

#[test]
fn stopped_anywhere_what_was_left_out_is_remembered() {
    let whole = two("routes-left");
    let all = stop::count(|| whole.leave(json!({ "lang": "pt" })).unwrap());
    // Before the first change there's nothing to remember, because nothing was published or kept.
    stop::everywhere(all - 1, |n| {
        let desk = two(&format!("routes-left-{n}"));
        assert_eq!(stop::after(n + 1, || desk.leave(json!({ "lang": "pt" }))).is_ok(), n + 1 == all);
        desk.is("Low Tide", "left");
        desk.publish("Low Tide").unwrap();
        assert!(!holds(&desk.out(), &[2]), "stopped at {n}");
    });
}

#[test]
fn each_folder_knows_what_was_stopped_in_it() {
    let desk = two("routes-folders");
    let (one, two) = (desk.out(), desk.0.0.join("two"));
    fs::create_dir(&two).unwrap();
    // As late as it can be and still not be public.
    let all = (0..).find(|n| stop::after(*n, || desk.publish("Low Tide")).is_ok() || holds(&one, &[2])).unwrap();
    assert!(all > 0 && !desk.notice().exists());
    desk.leave(json!({ "to": two })).unwrap();
    assert!(!holds(&two, &[2]) && holds(&one, &[2]));
    desk.publish("Low Tide").unwrap();
    assert!(!holds(&one, &[2]));
}

#[test]
fn what_goes_along_to_another_folder_is_named_and_never_private() {
    let desk = two("routes-carried");
    let comics = desk.0.0.join("comics");
    desk.0.put("Paper Fox/1.cbz", 7);
    desk.0.put("Night Boat/1.cbz", 8);
    for comic in ["Low Tide", "Paper Fox"] {
        desk.publish(comic).unwrap();
    }
    let keep = |place: &[u8], private| {
        let shelf = desk.shelf();
        shelf.keep_private(&shelf.series_at(place).unwrap().unwrap(), private).unwrap();
    };
    let names = |all: &Value| all.as_array().unwrap().iter().map(|one| one["title"].clone()).collect::<Vec<_>>();
    let other = |n: u8| {
        let to = desk.0.0.join(format!("other-{n}"));
        fs::create_dir(&to).unwrap();
        to
    };
    let look = |to: &Path| {
        let told = json!({ "series": desk.0.series()["Night Boat"], "to": to });
        desk.0.answer("publish", told).unwrap()
    };
    let to = other(1);
    let seen = look(&to);
    assert_eq!(names(&seen.data["also"]), ["Low Tide", "Paper Fox"]);
    assert!(seen.text.contains("so they go in it too:\n  Low Tide: ") && seen.text.contains("Hidden"), "{}", seen.text);
    keep(b"Low Tide/", true);
    // What you said yes to isn't what it is now.
    let told = json!({ "series": desk.0.series()["Night Boat"], "to": to, "check": seen.data["check"] });
    assert!(desk.0.ask("publish", told).unwrap_err().to_string().contains("Something changed"));
    let private = |how: &str, n: u8| {
        let to = other(n);
        let seen = look(&to).data;
        assert_eq!(
            (names(&seen["also"]), names(&seen["stay"])),
            (vec![json!("Paper Fox")], vec![json!("Low Tide")]),
            "{how}"
        );
        let was = fs::read(desk.0.0.join("home/published.json")).unwrap();
        assert_eq!(desk.publish_as("Night Boat", json!({ "to": to })).unwrap()["chapters"], 2, "{how}");
        assert!(!holds(&to, &[2, 3]), "{how}");
        // The next one starts from the same place.
        fs::write(desk.0.0.join("home/published.json"), was).unwrap();
    };
    private("private", 2);
    desk.0.put("Low Tide/Hidden.cbz", 3);
    private("edited since", 3);
    fs::rename(comics.join("Low Tide/Hidden.cbz"), comics.join("Low Tide/Other.cbz")).unwrap();
    private("renamed since", 4);
}

#[test]
fn a_comic_whose_folder_was_renamed_goes_on_under_its_title() {
    let desk = two("routes-title");
    desk.publish("Low Tide").unwrap();
    let comics = desk.0.0.join("comics");
    fs::rename(comics.join("Low Tide"), comics.join("Low Tide (done)")).unwrap();
    desk.0.put("Low Tide (done)/3.cbz", 3);
    let seen = desk.look("Low Tide (done)");
    assert_eq!((&seen["title"], &seen["ready"], &seen["first"]), (&json!("Low Tide"), &json!(1), &json!(false)));
    assert_eq!(desk.publish("Low Tide (done)").unwrap()["chapters"], 3);
    // Another comic still can't take it.
    desk.0.put("Paper Fox/1.cbz", 7);
    let taken = desk.publish_as("Paper Fox", json!({ "title": "Low Tide" })).unwrap_err();
    assert!(taken.contains("another comic called “Low Tide”"), "{taken}");
}
