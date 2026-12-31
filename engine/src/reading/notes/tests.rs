//! What a person asks for, and what comes back.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;
use crate::entry::tests::Home;

fn shelf(name: &str) -> (Home, String) {
    let home = Home::new(name);
    home.put("Low Tide/Low Tide 1.cbz", 1);
    home.ask("look", json!({})).unwrap();
    let release = home.ask("shelf", json!({})).unwrap()["works"][0]["release"].as_str().unwrap().to_string();
    (home, release)
}

#[test]
fn a_highlight_keeps_its_words_when_a_note_is_added() {
    let (home, release) = shelf("note");
    let told =
        json!({ "release": release, "page": 1, "quote": "the tide", "boxes": "100 200 3000 150 100 360 900 150" });
    let id = home.ask("note", told).unwrap()["id"].clone();
    home.ask("note", json!({ "release": release, "page": 1, "id": id, "note": " Come back here " })).unwrap();
    let all = home.ask("notes", json!({ "release": release })).unwrap();
    let one = &all["notes"][0];
    assert_eq!((one["quote"].as_str(), one["note"].as_str()), (Some("the tide"), Some("Come back here")));
    assert_eq!(one["boxes"], json!([[100, 200, 3000, 150], [100, 360, 900, 150]]));
    let listed = home.ask("notes", json!({})).unwrap();
    assert_eq!((&listed["notes"][0]["id"], &listed["notes"][0]["release"]), (&id, &json!(release)));
    home.ask("note", json!({ "release": release, "id": id, "off": true })).unwrap();
    assert_eq!(home.ask("notes", json!({})).unwrap()["notes"], json!([]));
}

#[test]
fn what_isnt_on_the_page_is_refused() {
    let (home, release) = shelf("note-refused");
    for wrong in [
        json!({}),
        json!({ "note": "   " }),
        json!({ "note": "there", "page": 9 }),
        json!({ "boxes": "9000 0 2000 10" }),
        json!({ "boxes": "1 2 3" }),
        json!({ "boxes": "0 0 0 10" }),
        json!({ "line": "1 2 3" }),
        json!({ "line": "1 10001" }),
        json!({ "id": "512", "note": "there" }),
        json!({ "off": true }),
    ] {
        let mut told = json!({ "release": release, "page": 1 });
        wrong.as_object().unwrap().iter().for_each(|(name, value)| told[name] = value.clone());
        assert!(home.ask("note", told).is_err(), "{wrong}");
    }
    assert_eq!(home.ask("notes", json!({ "release": release })).unwrap()["notes"], json!([]));
}

#[test]
fn a_line_is_kept_and_no_agent_is_offered_any_of_it() {
    let (home, release) = shelf("note-line");
    home.ask("note", json!({ "release": release, "page": 1, "line": "1 2 3 4 5 6", "pen": 60 })).unwrap();
    let all = home.ask("notes", json!({ "release": release })).unwrap();
    assert_eq!((&all["notes"][0]["line"], &all["notes"][0]["pen"]), (&json!([[1, 2], [3, 4], [5, 6]]), &json!(60)));
    for name in ["note", "notes"] {
        assert!(crate::action::for_agent(name).is_err());
    }
}
