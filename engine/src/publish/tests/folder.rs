//! What's in the folder a comic is published to, before and after.
use super::{Desk, page, stop};
use ferry_core::Print;
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};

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
    // Closed just before the notice, which goes last. Its name there says it was still being written.
    let wrote = |n: usize| stop::after(n, || desk.publish("Low Tide")).is_ok();
    let parts = || {
        ["", "f", "by"]
            .iter()
            .flat_map(|dir| fs::read_dir(desk.out().join(dir)).into_iter().flatten())
            .filter(|e| e.as_ref().unwrap().file_name().to_str().unwrap().ends_with(".part"))
    };
    let by = || fs::read_dir(desk.out().join("by")).is_ok_and(|mut all| all.next().is_some());
    assert!((0..).any(|n| by() || wrote(n)) && !desk.notice().exists());
    assert_eq!(parts().count(), 1);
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
    assert_eq!(parts().count(), 0);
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
    let all: BTreeMap<PathBuf, (Vec<Print>, Vec<String>)> = serde_json::from_slice(&raw).unwrap();
    let (ours, _) = &all[&desk.out().canonicalize().unwrap()];
    assert!(!ours.contains(&Print::of(&page(1))), "a page that's been public already is never cleared");
    assert!(!ours.is_empty());
}

#[test]
fn a_folder_that_cant_be_written_to_says_so() {
    let desk = Desk::new("publish-denied").named();
    desk.0.put("Low Tide/1.cbz", 1);
    desk.publish("Low Tide").unwrap();
    desk.0.put("Low Tide/2.cbz", 2);
    let (may, files) = (|mode| fs::Permissions::from_mode(mode), desk.out().join("f"));
    fs::set_permissions(&files, may(0o500)).unwrap();
    let why = [desk.publish("Low Tide").unwrap_err(), {
        let said = desk.0.ask("profile", json!({ "about": "The sea" }));
        said.map_or_else(|e| e.to_string(), |said| said["why"].to_string())
    }];
    fs::set_permissions(&files, may(0o755)).unwrap();
    assert!(why.iter().all(|why| why.contains("isn’t allowed to write to that folder")), "{why:?}");
    desk.publish("Low Tide").unwrap();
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

#[test]
fn a_link_to_somewhere_else_is_never_followed() {
    let desk = Desk::new("publish-links").named();
    desk.0.put("Low Tide/1.cbz", 1);
    fs::write(desk.out().join("index.html"), "my own page").unwrap();
    let inside = desk.0.0.join("comics/Empty");
    fs::create_dir(&inside).unwrap();
    symlink(&inside, desk.out().join("Ann Lee")).unwrap();
    let to = desk.publish("Low Tide").unwrap()["to"].as_str().unwrap().to_string();
    assert!(to.ends_with("out/Ann Lee 2"), "{to}");
    assert_eq!(fs::read_dir(&inside).unwrap().count(), 0);
    // And not where a folder of ours was, either.
    for dir in ["f", "by"] {
        let (at, away) = (PathBuf::from(&to).join(dir), desk.0.0.join(format!("away-{dir}")));
        fs::rename(&at, &away).unwrap();
        fs::write(away.join(".ferry-7.part"), "mine").unwrap();
        symlink(&away, &at).unwrap();
        desk.0.put("Low Tide/2.cbz", 2);
        let had = fs::read_dir(&away).unwrap().count();
        assert!(desk.publish("Low Tide").unwrap_err().contains("is a link to somewhere else"));
        assert_eq!(fs::read_dir(&away).unwrap().count(), had);
        fs::remove_file(&at).unwrap();
        fs::rename(&away, &at).unwrap();
    }
}

#[test]
fn whats_yours_in_the_folder_stays_as_you_left_it() {
    // Ferry never wrote this, so it isn't Ferry's to remove, whatever it's called.
    let with = |name: &str, dir: &str| {
        let desk = Desk::new(name).named();
        desk.0.put("Low Tide/1.cbz", 1);
        fs::create_dir_all(desk.out().join(dir)).unwrap();
        let part = desk.out().join(dir).join(".ferry-9.part");
        fs::write(&part, "mine").unwrap();
        assert!(desk.publish("Low Tide").unwrap()["to"].as_str().unwrap().ends_with("out/Ann Lee"));
        assert_eq!(fs::read(&part).unwrap(), b"mine");
        desk
    };
    with("publish-yours-f", "f");
    let desk = with("publish-yours", "");
    let page = desk.out().join("Ann Lee/index.html");
    let made = fs::read_to_string(&page).unwrap();
    let publish = |n: u8, name: &str| {
        desk.0.put(&format!("Low Tide/{n}.cbz"), n);
        desk.0.ask("profile", json!({ "name": name })).unwrap();
        desk.publish("Low Tide").unwrap();
        fs::read_to_string(&page).unwrap()
    };
    assert_eq!(publish(2, "Ann <b>"), made.replace("Ann Lee", "Ann &#60;b&#62;"));
    let edited = made.replace("</h1>", "</h1>\n<p>Hello");
    fs::write(&page, &edited).unwrap();
    assert_eq!(publish(3, "Ann Lee"), edited);
}
