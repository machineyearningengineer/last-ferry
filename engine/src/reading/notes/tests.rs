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

#[test]
fn notes_are_found_by_what_they_say_and_by_series() {
    let (home, release) = shelf("note-find");
    home.put("Night Boat/Night Boat 1.cbz", 2);
    home.ask("look", json!({})).unwrap();
    let works = home.ask("shelf", json!({})).unwrap()["works"].as_array().unwrap().clone();
    let boat = works.iter().find(|w| w["release"] != json!(release)).unwrap()["release"].clone();
    home.ask("note", json!({ "release": boat, "page": 1, "note": "The café at dawn" })).unwrap();
    for n in 0..6 {
        home.ask("note", json!({ "release": release, "page": 1, "note": format!("lamp {n}") })).unwrap();
    }
    home.ask("note", json!({ "release": release, "page": 1, "quote": "AT DAWN", "boxes": "1 1 9 9" })).unwrap();
    let said = |asked| {
        let told = home.ask("notes", asked).unwrap();
        let all = told["notes"].as_array().unwrap().iter();
        let all = all.map(|n| format!("{}{}", n["note"].as_str().unwrap(), n["quote"].as_str().unwrap()));
        (all.collect::<Vec<_>>(), told["next"].clone())
    };
    assert_eq!(said(json!({ "words": "dawn" })).0, ["AT DAWN", "The café at dawn"]);
    assert_eq!(said(json!({ "words": "Dawn  CAFE" })).0, ["The café at dawn"], "in any order, without accents");
    assert_eq!(said(json!({ "words": "night boat" })).0, ["The café at dawn"], "or by what it's in");
    assert_eq!(said(json!({ "words": "nowhere" })).0, [""; 0]);
    // A full list is full of what you asked for, however much else was written after it.
    let (first, next) = said(json!({ "words": "dawn", "most": 1 }));
    assert_eq!(first, ["AT DAWN"]);
    assert_eq!(said(json!({ "words": "dawn", "most": 1, "before": next })).0, ["The café at dawn"]);
    let series = home.ask("series", json!({})).unwrap()["series"].clone();
    let id = |title: &str| series.as_array().unwrap().iter().find(|s| s["title"] == title).unwrap()["id"].clone();
    assert_eq!(said(json!({ "series": id("Night Boat") })).0, ["The café at dawn"]);
    assert_eq!(said(json!({ "series": id("Low Tide"), "words": "dawn" })).0, ["AT DAWN"]);
    assert!(home.ask("notes", json!({ "series": "nonsense" })).is_err());
}

#[test]
fn a_series_you_renamed_is_found_and_shown_by_either_name() {
    let (home, release) = shelf("note-renamed");
    home.ask("note", json!({ "release": release, "page": 1, "note": "lamp" })).unwrap();
    let series = home.ask("series", json!({})).unwrap()["series"][0]["id"].clone();
    home.ask("correct", json!({ "series": series, "title": "Ebb and Flow" })).unwrap();
    for words in ["ebb", "low tide", "flow lamp", ""] {
        let told = home.ask("notes", json!({ "words": words })).unwrap();
        assert_eq!(told["notes"][0]["series"], "Ebb and Flow", "{words}");
    }
    home.ask("correct", json!({ "series": series, "reset": true })).unwrap();
    assert_eq!(home.ask("notes", json!({ "words": "ebb" })).unwrap()["notes"], json!([]));
    assert_eq!(home.ask("notes", json!({})).unwrap()["notes"][0]["series"], "Low Tide");
}

#[test]
fn marks_with_no_letters_in_them_are_found_as_they_were_written() {
    let (home, release) = shelf("note-marks");
    for note in ["I ❤\u{fe0f} this", "Who is that?", "And then… nothing", "plain"] {
        home.ask("note", json!({ "release": release, "page": 1, "note": note })).unwrap();
    }
    let said = |words: &str| {
        let told = home.ask("notes", json!({ "words": words })).unwrap();
        told["notes"].as_array().unwrap().iter().map(|n| n["note"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(said("❤"), ["I ❤\u{fe0f} this"]);
    assert_eq!(said("❤\u{fe0f}"), ["I ❤\u{fe0f} this"]);
    assert_eq!(said(" ? "), ["Who is that?"]);
    assert_eq!(said("..."), ["And then… nothing"]);
    assert_eq!(said("? ❤"), [""; 0], "all of them, like words");
    assert_eq!(said("☂"), [""; 0]);
    // Beside a word, a mark is only how you typed it. Nothing but spaces is nothing to look for.
    assert_eq!(said("plain!").len(), 1);
    assert_eq!(said("  ").len(), 4);
}
