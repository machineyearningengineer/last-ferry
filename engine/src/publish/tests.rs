#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::profile::{line, short, shown};
use crate::{entry::tests::Home, shelf::Shelf};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

struct Desk(Home);
impl Desk {
    fn new(name: &str) -> Desk {
        let desk = Desk(Home::new(name));
        fs::create_dir_all(desk.out()).unwrap();
        desk
    }
    fn out(&self) -> PathBuf {
        self.0.0.join("out")
    }
    fn named(self) -> Desk {
        self.0.ask("profile", json!({ "name": "Ann Lee" })).unwrap();
        self
    }
    fn shelf(&self) -> Shelf {
        Shelf::open(&self.0.0.join("home"), &self.0.0.join("comics").canonicalize().unwrap()).unwrap()
    }
    fn look(&self, title: &str) -> Value {
        self.0.ask("publish", json!({ "series": self.0.series()[title], "to": self.out() })).unwrap()
    }
    fn publish(&self, title: &str) -> Result<Value, String> {
        let (id, seen) = (self.0.series()[title].clone(), self.look(title));
        let told = json!({ "series": id, "to": self.out(), "check": seen["check"] });
        self.0.ask("publish", told).map_err(|e| e.to_string())
    }
}

#[test]
fn what_somebody_says_about_themselves_is_one_plain_line() {
    assert_eq!(line(" Ann\n\tLee\u{202e}gnp ", 100).unwrap(), "Ann Lee gnp");
    assert_eq!(line("\u{200b}\u{2066}", 100), None);
    assert_eq!(line(&"é".repeat(500), 300).unwrap().chars().count(), 300);
    let links = [
        "https://example.org/ann",
        "http://example.org",
        "javascript:alert(1)",
        "https://ann@example.org",
        "https://exаmple.org", // the а is Cyrillic
        "https://",
        "https://example.org/\u{202e}",
        "file:///etc/passwd",
    ]
    .map(String::from);
    assert_eq!(shown(Some("x\0y"), &links), ("x y".into(), vec!["https://example.org/ann".into()]));
    assert_eq!(shown(None, &vec![links[0].clone(); 50]).1.len(), 5);
    assert_eq!(short("abcdefghijklmnop"), "abcd efgh ijkl");
}

#[test]
fn a_comic_from_a_server_is_never_published_even_once_its_shared_or_moved() {
    let desk = Desk::new("publish-server").named();
    desk.shelf().keep_from(b"Harbour/", "abc Komga").unwrap();
    desk.0.put("Harbour/1.cbz", 1);
    let why = |title: &str| desk.look(title)["chapters"][0]["why"].as_str().unwrap_or("nothing").to_string();
    assert!(why("Harbour").contains("It came from Komga, an online server"), "{}", why("Harbour"));
    let shelf = desk.shelf();
    shelf.keep_private(&shelf.series_at(b"Harbour/").unwrap().unwrap(), false).unwrap();
    drop(shelf);
    assert!(why("Harbour").contains("Komga"), "{}", why("Harbour"));
    assert!(desk.publish("Harbour").unwrap_err().contains("Komga"));
    let comics = desk.0.0.join("comics");
    fs::create_dir(comics.join("Mine")).unwrap();
    fs::rename(comics.join("Harbour/1.cbz"), comics.join("Mine/1.cbz")).unwrap();
    assert!(why("Mine").contains("Komga"), "{}", why("Mine"));
    assert_eq!(fs::read_dir(desk.out()).unwrap().count(), 0);
}

#[test]
fn a_folder_with_something_else_in_it_is_left_alone() {
    let desk = Desk::new("publish-folder").named();
    desk.0.put("Low Tide/1.cbz", 1);
    fs::write(desk.out().join("index.html"), "my own page").unwrap();
    let to = desk.publish("Low Tide").unwrap()["to"].as_str().unwrap().to_string();
    assert!(to.ends_with("out/Ann Lee"), "{to}");
    assert_eq!(fs::read_to_string(desk.out().join("index.html")).unwrap(), "my own page");
    // The next time it finds its own, from the same place.
    desk.0.put("Low Tide/2.cbz", 2);
    let again = desk.publish("Low Tide").unwrap();
    assert_eq!((again["to"].as_str().unwrap(), &again["chapters"]), (to.as_str(), &json!(2)));
    // So does a choice of the same place, once she goes by another name.
    desk.0.ask("profile", json!({ "name": "Ann L" })).unwrap();
    desk.0.put("Low Tide/4.cbz", 4);
    assert_eq!(desk.publish("Low Tide").unwrap()["to"], to);
    // A page that says it's hers and isn't readable stops everything.
    let by = fs::read_dir(format!("{to}/by")).unwrap().next().unwrap().unwrap().path();
    fs::write(&by, "{}").unwrap();
    desk.0.put("Low Tide/3.cbz", 3);
    let wrong = desk.0.ask("publish", {
        let id = desk.0.series()["Low Tide"].clone();
        let seen = desk.0.ask("publish", json!({ "series": id })).unwrap();
        json!({ "series": id, "check": seen["check"] })
    });
    assert!(wrong.unwrap_err().to_string().contains("is damaged"));
    assert_eq!(fs::read(&by).unwrap(), b"{}");
}

#[test]
fn a_chapter_put_right_takes_the_place_of_the_old_one() {
    let desk = Desk::new("publish-fixed").named();
    for (name, n) in [("1", 1), ("2", 2)] {
        desk.0.put(&format!("Low Tide/{name}.cbz"), n);
    }
    desk.publish("Low Tide").unwrap();
    let seen = desk.look("Low Tide");
    assert_eq!((&seen["ready"], &seen["first"]), (&json!(0), &json!(false)));
    let id = desk.0.series()["Low Tide"].clone();
    // Saying something new about it signs every chapter again, and none is listed twice.
    let told = |more: Value| {
        let mut told = json!({ "series": id, "lang": "pt", "people": "Ann Lee, Bo" });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        desk.0.ask("publish", told)
    };
    let seen = told(json!({})).unwrap();
    assert_eq!(seen["reworded"], true);
    let done = told(json!({ "check": seen["check"] })).unwrap();
    assert_eq!(done["chapters"], 2);
    let after = desk.look("Low Tide");
    assert_eq!(
        (&after["lang"], &after["people"], &after["ready"]),
        (&json!(["pt"]), &json!(["Ann Lee", "Bo"]), &json!(0))
    );
}

#[test]
fn what_you_leave_out_stays_out() {
    let desk = Desk::new("publish-left").named();
    for (name, n) in [("1", 1), ("2", 2)] {
        desk.0.put(&format!("Low Tide/{name}.cbz"), n);
    }
    let (id, seen) = (desk.0.series()["Low Tide"].clone(), desk.look("Low Tide"));
    let told = json!({ "series": id, "to": desk.out(), "leave": seen["chapters"][1]["release"], "lang": "en" });
    let mut told = told.as_object().unwrap().clone();
    let seen = desk.0.ask("publish", told.clone().into()).unwrap();
    assert_eq!((&seen["ready"], &seen["chapters"][1]["state"]), (&json!(1), &json!("left")));
    told.insert("check".into(), seen["check"].clone());
    assert_eq!(desk.0.ask("publish", told.into()).unwrap()["chapters"], 1);
    assert_eq!(desk.look("Low Tide")["ready"], 1);
}
