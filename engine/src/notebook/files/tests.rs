//! Only what Ferry wrote is Ferry's to change.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;
use crate::entry::tests::Home;
use serde_json::json;

fn want(id: &str, name: &str, says: &str) -> Want {
    let title = format!("title: \"{name}\"");
    Want { id: id.into(), text: format!("---\n{title}\n{SEAL}\n---\n\n{says}\n"), title, name: name.into() }
}
fn all(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> = fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    all.sort_unstable();
    all
}
fn place(name: &str) -> Home {
    let home = Home::new(name);
    fs::create_dir(home.0.join("out")).unwrap();
    home
}

#[test]
fn it_keeps_its_own_file_up_to_date_and_leaves_the_rest_alone() {
    let home = place("files-own");
    let dir = home.0.join("out");
    fs::write(dir.join("Low Tide.md"), "mine").unwrap();
    fs::write(dir.join("other.md"), "ferry: 1 pretends to be").unwrap();
    std::os::unix::fs::symlink(dir.join("other.md"), dir.join("link.md")).unwrap();
    let one = keep(&dir, ".md", "me", &[want("a", "Low Tide", "one")], false).unwrap();
    assert_eq!((one.names, one.written), (vec!["Low Tide 2.md".into()], 1));
    let same = keep(&dir, ".md", "me", &[want("a", "Low Tide", "one")], false).unwrap();
    assert_eq!((same.written, same.removed), (0, 0));
    // A new title keeps the name, so links to it still work.
    let two = keep(&dir, ".md", "me", &[want("a", "High Tide", "two")], false).unwrap();
    assert_eq!((two.names, two.written), (vec!["Low Tide 2.md".into()], 1));
    assert!(fs::read_to_string(dir.join("Low Tide 2.md")).unwrap().contains("two"));
    let none = keep(&dir, ".md", "me", &[], false).unwrap();
    assert_eq!((none.removed, all(&dir)), (1, vec!["Low Tide.md".into(), "link.md".into(), "other.md".into()]));
    assert_eq!(fs::read_to_string(dir.join("Low Tide.md")).unwrap(), "mine");
}

#[test]
fn a_file_you_changed_or_moved_is_yours() {
    let home = place("files-changed");
    let dir = home.0.join("out");
    let wants = |says| [want("a", "Café", says)];
    keep(&dir, ".md", "me", &wants("one"), false).unwrap();
    let at = dir.join("Café.md");
    let mine = fs::read_to_string(&at).unwrap() + "and me";
    fs::write(&at, &mine).unwrap();
    assert_eq!(keep(&dir, ".md", "me", &wants("two"), false).unwrap().names, ["Café 2.md"]);
    fs::rename(dir.join("Café 2.md"), dir.join("Moved.md")).unwrap();
    assert_eq!(keep(&dir, ".md", "me", &wants("three"), false).unwrap().names, ["Café 2.md"]);
    keep(&dir, ".md", "me", &[], false).unwrap();
    assert_eq!(all(&dir).len(), 2);
    assert_eq!(fs::read_to_string(&at).unwrap(), mine);
    assert!(fs::read_to_string(dir.join("Moved.md")).unwrap().contains("two"));
}

#[test]
fn two_devices_dont_take_turns_at_one_file() {
    let home = place("files-two");
    let dir = home.0.join("out");
    keep(&dir, ".md", "desk", &[want("a", "Low Tide", "desk")], false).unwrap();
    // The folder is called something else on the phone.
    let phone = [want("b", "Low Tide", "phone")];
    let left = keep(&dir, ".md", "phone", &phone, false).unwrap();
    assert_eq!((left.theirs, left.written, left.names), (1, 0, vec!["Low Tide.md".into()]));
    keep(&dir, ".md", "phone", &[], false).unwrap();
    assert_eq!(all(&dir), ["Low Tide.md"]);
    assert_eq!(keep(&dir, ".md", "phone", &phone, true).unwrap().written, 1);
    assert_eq!(keep(&dir, ".md", "desk", &[want("a", "Low Tide", "desk")], false).unwrap().theirs, 1);
    assert!(fs::read_to_string(dir.join("Low Tide.md")).unwrap().contains("phone"));
}

#[test]
fn any_title_makes_a_name_that_stays_in_the_folder() {
    for (title, name) in
        [("../../etc", "etc"), ("a/b: c?", "a b c"), ("...", "Untitled"), ("", "Untitled"), ("海の音", "海の音")]
    {
        assert_eq!(safe(title), name);
    }
    assert!(safe(&"é".repeat(400)).len() <= 150);
    // It never fills a folder.
    let home = place("files-full");
    let dir = home.0.join("out");
    (1..=TRIES)
        .for_each(|n| fs::write(dir.join(if n == 1 { "A.md".into() } else { format!("A {n}.md") }), "x").unwrap());
    assert!(keep(&dir, ".md", "me", &[want("a", "A", "one")], false).is_err());
    assert_eq!(all(&dir).len(), TRIES);
}

#[test]
fn a_title_cant_hide_whose_file_it_is() {
    let home = place("files-title");
    let dir = home.0.join("out");
    for title in ["ferry: 1 me a b".to_string(), "Low ".repeat(900)] {
        let book = |says: &str| {
            let title = format!("title: {}", json!(title));
            let text = format!("---\n{SEAL}\n{title}\n---\n\n{says}\n");
            Want { id: "a".into(), text, title, name: "Low".into() }
        };
        assert_eq!(keep(&dir, ".md", "me", &[book("one")], false).unwrap().written, 1);
        let two = keep(&dir, ".md", "me", &[book("two")], false).unwrap();
        assert_eq!((two.written, all(&dir).len()), (1, 1));
        assert_eq!(keep(&dir, ".md", "me", &[], false).unwrap().removed, 1);
    }
}

#[test]
fn a_file_with_its_title_first_is_still_its_own() {
    let home = place("files-order");
    let dir = home.0.join("out");
    let old =
        Want { text: format!("---\ntitle: \"ferry: 1 x\"\n{SEAL}\n---\n\none\n"), ..want("a", "Low Tide", "one") };
    keep(&dir, ".md", "me", &[old], false).unwrap();
    let new = keep(&dir, ".md", "me", &[want("a", "Low Tide", "two")], false).unwrap();
    assert_eq!((new.written, all(&dir)), (1, vec!["Low Tide.md".into()]));
}
