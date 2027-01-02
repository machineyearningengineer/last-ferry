//! What's in the folder a comic is published to, before and after.
use super::{Desk, page};
use ferry_core::Print;
use serde_json::json;
use std::{fs, path::PathBuf};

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
fn a_publish_that_stopped_is_carried_on_in_the_same_folder() {
    let desk = Desk::new("publish-stopped").named();
    desk.pages("Low Tide/1.cbz", &[page(1), page(2)]);
    desk.pages("Low Tide/2.cbz", &[page(3)]);
    // As it is if Ferry is closed just before the notice, which goes last.
    desk.publish("Low Tide").unwrap();
    for notice in fs::read_dir(desk.out().join("by")).unwrap() {
        fs::remove_file(notice.unwrap().path()).unwrap();
    }
    fs::remove_file(desk.0.0.join("home/published.json")).unwrap();
    let wrote: Vec<Print> = [page(1), page(2), page(3)].iter().map(|page| Print::of(page)).collect();
    let doing = serde_json::to_vec(&(desk.out().canonicalize().unwrap(), &wrote)).unwrap();
    fs::write(desk.0.0.join("home/publishing.json"), doing).unwrap();
    for dir in ["", "f", "by"] {
        fs::write(desk.out().join(dir).join(".ferry-123.part"), "half").unwrap();
    }
    // Somebody else's page with the right kind of name was never written down, so it stays.
    let (mine, changed) = (desk.at(b"mine"), desk.at(&page(2)));
    fs::write(&mine, "mine").unwrap();
    fs::write(&changed, "changed since").unwrap();
    // This time the first chapter is left out, and its page goes, but only where it's still what Ferry wrote.
    let leave = desk.look("Low Tide")["chapters"][0]["same"].clone();
    let done = desk.publish_as("Low Tide", json!({ "leave": leave })).unwrap();
    assert_eq!((&done["to"], &done["chapters"]), (&json!(desk.out().canonicalize().unwrap()), &json!(1)));
    assert!(!desk.at(&page(1)).exists() && desk.at(&page(3)).exists());
    assert_eq!((fs::read(&mine).unwrap(), fs::read(&changed).unwrap()), (b"mine".to_vec(), b"changed since".to_vec()));
    assert!(["", "f", "by"].iter().all(|dir| !desk.out().join(dir).join(".ferry-123.part").exists()));
    assert!(!desk.0.0.join("home/publishing.json").exists());
}

#[test]
fn whats_written_down_is_what_wasnt_there_before() {
    let desk = Desk::new("publish-begun").named();
    desk.0.put("Low Tide/1.cbz", 1);
    desk.publish("Low Tide").unwrap();
    // The next chapter's page isn't a file any more by the time it's wanted, so it stops partway.
    desk.pages("Low Tide/2.cbz", &[page(1), page(2)]);
    fs::create_dir(desk.at(&page(2))).unwrap();
    desk.publish("Low Tide").unwrap_err();
    let raw = fs::read(desk.0.0.join("home/publishing.json")).unwrap();
    let (_, ours): (PathBuf, Vec<Print>) = serde_json::from_slice(&raw).unwrap();
    assert!(!ours.contains(&Print::of(&page(1))), "a page that's been public already is never cleared");
    assert!(!ours.is_empty());
}

#[test]
fn a_page_that_went_bad_in_the_folder_is_put_right() {
    let desk = Desk::new("publish-bad").named();
    desk.0.put("Low Tide/1.cbz", 1);
    desk.publish("Low Tide").unwrap();
    let at = desk.at(&page(1));
    fs::write(&at, vec![0; page(1).len()]).unwrap();
    desk.0.put("Low Tide/2.cbz", 2);
    desk.publish("Low Tide").unwrap();
    assert_eq!(fs::read(&at).unwrap(), page(1));
    assert!(desk.out().join(".nojekyll").exists());
    assert!(desk.files().iter().all(|name| Print::read(name).is_some()), "{:?}", desk.files());
}

#[test]
fn a_long_chapter_and_a_full_shelf_are_fine() {
    let desk = Desk::new("publish-long").named();
    let pages: Vec<_> = (0..120).map(page).collect();
    desk.pages("Low Tide/1.cbz", &pages);
    desk.0.put("Paper Fox/1.cbz", 200);
    assert_eq!(desk.publish("Low Tide").unwrap()["chapters"], 1);
    // Looking at a short one never reads all the pages of the others.
    assert_eq!(desk.publish("Paper Fox").unwrap()["chapters"], 2);
    assert!(pages.iter().all(|page| desk.at(page).exists()));
}
