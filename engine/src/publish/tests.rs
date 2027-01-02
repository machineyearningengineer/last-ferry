#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::{
    State,
    choice::agreed,
    profile::{called, line, looks, short, shown},
    review,
};
use crate::{
    action::Asked,
    disk,
    entry::tests::{Home, page},
    shelf::Shelf,
    sign,
};
use ferry_core::{Print, archive::Writer, http::Thing};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

mod folder;
mod routes;
pub(super) mod stop;
mod together;
mod words;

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
        self.publish_as(title, json!({}))
    }
    /// Looks and then publishes what it showed, with the same words both times.
    fn publish_as(&self, title: &str, more: Value) -> Result<Value, String> {
        let mut told = json!({ "series": self.0.series()[title], "to": self.out() });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let seen = self.0.ask("publish", told.clone()).map_err(|e| e.to_string())?;
        told["check"] = seen["check"].clone();
        self.0.ask("publish", told).map_err(|e| e.to_string())
    }
    fn states(&self, title: &str) -> Vec<String> {
        let chapters = self.look(title)["chapters"].as_array().unwrap().clone();
        chapters.iter().map(|c| c["state"].as_str().unwrap().into()).collect()
    }
    /// A comic with these pages.
    fn pages(&self, name: &str, pages: &[Vec<u8>]) {
        let at = self.0.0.join("comics").join(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        let (mut zip, mut file) = (Writer::default(), vec![]);
        for (n, page) in pages.iter().enumerate() {
            file.extend(zip.add(&format!("{n:03}.png"), page).unwrap());
            file.extend(page);
        }
        file.extend(zip.finish().unwrap());
        fs::write(at, file).unwrap();
    }
    /// What tells everybody what's newest in this folder. It goes there last.
    fn notice(&self) -> PathBuf {
        let key = disk::key(&self.0.0.join("home")).unwrap().public();
        self.out().join(Thing::Newest(key).path().trim_start_matches('/'))
    }
    /// The names in `f`.
    fn files(&self) -> Vec<String> {
        let all = fs::read_dir(self.out().join("f")).unwrap();
        all.map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }
    /// Where this page would be in the folder.
    fn at(&self, page: &[u8]) -> PathBuf {
        self.out().join("f").join(Print::of(page).to_string())
    }
}

#[test]
fn what_somebody_says_about_themselves_is_one_plain_line() {
    assert_eq!(line(" Ann\n\tLee\u{202e}gnp ", 100).unwrap(), "Ann Leegnp");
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
    let many: Vec<String> = (0..50).map(|n| format!("https://example.org/{n}")).collect();
    assert_eq!(shown(None, &many).1.len(), 5);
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
    let told = json!({ "series": id, "to": desk.out(), "leave": seen["chapters"][1]["same"], "lang": "en" });
    let mut told = told.as_object().unwrap().clone();
    let seen = desk.0.ask("publish", told.clone().into()).unwrap();
    assert_eq!((&seen["ready"], &seen["chapters"][1]["state"]), (&json!(1), &json!("left")));
    told.insert("check".into(), seen["check"].clone());
    assert_eq!(desk.0.ask("publish", told.into()).unwrap()["chapters"], 1);
    // Nobody has to remember to leave it out again, even once its pages are signed with something new said about it.
    assert_eq!(desk.states("Low Tide"), ["published", "left"]);
    desk.0.put("Low Tide/3.cbz", 3);
    assert_eq!(desk.publish_as("Low Tide", json!({ "lang": "pt" })).unwrap()["chapters"], 2);
    assert_eq!(desk.states("Low Tide"), ["published", "left", "published"]);
    // Another comic has nothing to do with it.
    desk.0.put("Paper Fox/1.cbz", 9);
    desk.publish_as("Paper Fox", json!({ "leave": "" })).unwrap();
    assert_eq!(desk.states("Low Tide"), ["published", "left", "published"]);
    // Until you change your mind.
    assert_eq!(desk.publish_as("Low Tide", json!({ "leave": "" })).unwrap()["added"], 1);
    assert_eq!(desk.states("Low Tide"), ["published"; 3]);
    assert!(desk.publish_as("Low Tide", json!({ "leave": "nonsense" })).unwrap_err().contains("`leave` takes"));
}

#[test]
fn a_chapter_left_out_stays_out_after_a_try_that_failed() {
    let desk = Desk::new("publish-failed").named();
    for n in [1, 2] {
        desk.0.put(&format!("Low Tide/{n}.cbz"), n);
    }
    let seen = desk.look("Low Tide");
    let leave = seen["chapters"][1]["same"].clone();
    let releases = |seen: &Value| -> Vec<Value> {
        seen["chapters"].as_array().unwrap().iter().map(|c| c["release"].clone()).collect()
    };
    let missing = json!({ "leave": leave, "lang": "pt", "to": desk.out().join("missing") });
    assert!(desk.publish_as("Low Tide", missing).unwrap_err().contains("There’s no folder"));
    // The folder is checked first, so nothing was signed.
    assert_eq!(releases(&desk.look("Low Tide")), releases(&seen));
    // Even if the chapters were signed again and then it stopped, the one left out is the same one.
    let shelf = desk.shelf();
    let series = shelf.series_at(b"Low Tide/").unwrap().unwrap();
    shelf.say_of(&series, Some("pt".into()), None).unwrap();
    sign::refresh(&shelf, &desk.0.0.join("home")).unwrap();
    drop(shelf);
    assert_ne!(releases(&desk.look("Low Tide")), releases(&seen));
    // Nobody says it again.
    assert_eq!(desk.publish("Low Tide").unwrap()["chapters"], 1);
    assert!(desk.at(&page(1)).exists() && !desk.at(&page(2)).exists());
}

#[test]
fn a_chapter_that_arrives_after_you_looked_waits() {
    let desk = Desk::new("publish-late").named();
    for n in [1, 2] {
        desk.0.put(&format!("Low Tide/{n}.cbz"), n);
    }
    let told = json!({ "series": desk.0.series()["Low Tide"], "leave": desk.look("Low Tide")["chapters"][1]["same"] });
    let (home, comics) = (desk.0.0.join("home"), desk.0.0.join("comics"));
    let asked = Asked { folder: &comics, home: &home, told: told.as_object().unwrap(), say: &|_| {} };
    let (shelf, by) = (desk.shelf(), disk::key(&home).unwrap().public());
    let state = State::read(&home).unwrap();
    let saw = review(&asked, &shelf, &state, by, None).unwrap().rows;
    desk.0.put("Low Tide/3.cbz", 3);
    desk.0.series();
    sign::refresh(&shelf, &home).unwrap();
    let now = review(&asked, &shelf, &state, by, None).unwrap().rows;
    assert_eq!((saw.len(), now.len()), (2, 3));
    let titles: Vec<_> = agreed(&saw, now).unwrap().into_iter().map(|out| out.item.title.unwrap()).collect();
    assert_eq!(titles, ["1"]);
}

#[test]
fn details_from_a_camera_are_said_first_and_only_when_there_are_some() {
    let desk = Desk::new("publish-camera").named();
    let camera = |n: u8| [&page(n)[..33], &[0, 0, 0, 0], b"eXIf", &[0; 4], &page(n)[33..]].concat();
    desk.0.put("Low Tide/1.cbz", 1);
    assert_eq!(desk.look("Low Tide")["details"], json!(null));
    desk.pages("Low Tide/2.cbz", &[camera(2), camera(3), page(4)]);
    let told = json!({ "series": desk.0.series()["Low Tide"], "to": desk.out() });
    let answer = desk.0.answer("publish", told).unwrap();
    let says = "2 pages hold details a camera or an app added, which can include a name or where they were taken.";
    assert_eq!(answer.data["details"], says);
    assert!(answer.text.contains(says), "{}", answer.text);
    // It's only about what would go out.
    let leave = json!({ "series": desk.0.series()["Low Tide"], "leave": answer.data["chapters"][1]["same"] });
    assert_eq!(desk.0.ask("publish", leave).unwrap()["details"], json!(null));
    // One that's cut short can't be looked at, and Ferry says that too.
    let short = page(5);
    desk.pages("Night Boat/1.cbz", &[short[..short.len() - 12].to_vec()]);
    assert!(desk.look("Night Boat")["details"].as_str().unwrap().starts_with("Ferry hasn’t looked at every page"));
    // The pages go out as they are.
    desk.publish_as("Low Tide", json!({ "leave": "" })).unwrap();
    assert_eq!(fs::read(desk.at(&camera(2))).unwrap(), camera(2));
}

#[test]
fn names_that_look_the_same_count_as_the_same() {
    for hidden in ["\u{200c}", "\u{200d}", "\u{3164}", "\u{fe0f}", "\u{e0061}", "\u{200b}", "\u{202e}"] {
        for name in [format!("Ann{hidden} Lee"), format!("Ann Lee{hidden}"), format!("{hidden}A{hidden}nn Lee")] {
            assert_eq!(looks(&name), looks("Ann Lee"), "{name:?}");
        }
    }
    assert_ne!(looks("Ann Lee"), looks("Ann Leo"));
    assert_eq!(looks("می\u{200c}خواهم"), looks("میخواهم"));
    // Persian needs its joiner, and an emoji needs its own.
    for name in ["علی\u{200c}رضا", "क्\u{200d}ष", "Ann 👩\u{200d}🚀"] {
        assert_eq!(called(name).unwrap(), name);
    }
}
