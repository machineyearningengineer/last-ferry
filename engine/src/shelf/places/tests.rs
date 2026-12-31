use crate::entry::tests::Home;
use serde_json::{Value as Json, json};

fn all(home: &Home, id: &Json) -> Vec<Json> {
    home.ask("shelf", json!({ "series": id })).unwrap()["works"].as_array().unwrap().clone()
}
fn done(home: &Home, id: &Json) -> Vec<bool> {
    all(home, id).iter().map(|w| w["done"].as_bool().unwrap()).collect()
}

#[test]
fn everything_up_to_a_chapter_and_back_again() {
    let home = Home::new("upto");
    for n in 1..=5 {
        home.put(&format!("Ash/Chapter {n}.cbz"), n * 3);
    }
    let id = &home.series()["Ash"];
    let list = all(&home, id);
    let release = |n: usize| list[n - 1]["release"].clone();
    // One you finished, and one you only jumped into.
    home.ask("read", json!({ "release": release(2) })).unwrap();
    home.ask("read", json!({ "release": release(3), "page": 1, "skipped": true })).unwrap();
    let was = home.ask("read", json!({ "release": release(4), "upto": true })).unwrap()["was"].clone();
    assert_eq!(done(&home, id), [true, true, true, true, false]);
    assert_eq!(
        was,
        json!([
            { "release": release(1), "page": null }, { "release": release(3), "page": 1 }, { "release": release(4), "page": null }
        ])
    );
    let now = home.ask("reading", json!({})).unwrap();
    assert_eq!(now["series"][0]["now"]["release"], release(5), "the next one is what you carry on with");

    let again = home.ask("read", json!({ "release": release(4), "upto": true })).unwrap();
    assert_eq!(again["was"], json!([]), "there's nothing left to mark");
    for one in was.as_array().unwrap() {
        home.ask("read", json!({ "release": one["release"], "off": true })).unwrap();
        if one["page"].is_number() {
            home.ask("read", json!({ "release": one["release"], "page": one["page"], "skipped": true })).unwrap();
        }
    }
    assert_eq!(done(&home, id), [false, true, false, false, false]);
    assert_eq!(all(&home, id)[2]["page"], 1);
    let wrong = home.ask("read", json!({ "release": release(1), "upto": true, "off": true })).unwrap_err();
    assert_eq!(wrong.to_string(), "`upto` goes by itself");
}

#[test]
fn a_comic_place_round_trips_through_old_devices_and_links() {
    let home = Home::new("comic-place");
    home.put("Ash/Chapter 1.cbz", 1);
    let release = all(&home, &home.series()["Ash"])[0]["release"].clone();
    let fragment = format!("#/{}/1", release.as_str().unwrap());
    let read = home.ask("read", json!({"release":release,"place":r#"{"file":1}"#, "skipped":true})).unwrap();
    assert_eq!(read["page"], 1);
    assert_eq!(read["place"], "1");
    assert_eq!(read["fragment"], fragment);
    assert_eq!(read["done"], false);
    let pages = || home.ask("pages", json!({"release":release})).unwrap();
    assert_eq!(pages()["place"], "1");
    home.ask("mark", json!({"release":release,"place":read["place"]})).unwrap();
    let marks = home.ask("marks", json!({})).unwrap();
    assert_eq!(marks["marks"][0]["fragment"], fragment);
    assert_eq!(marks["marks"][0]["place"], "1");
    home.ask("mark", json!({"release":release,"page":1,"off":true})).unwrap();
    assert_eq!(pages()["marks"], json!([]));
    assert_eq!(home.ask("mark", json!({"release":release,"whole":true})).unwrap()["starred"], true);
    assert_eq!(pages()["starred"], true);
    let marks = home.ask("marks", json!({"series":home.series()["Ash"]})).unwrap();
    assert_eq!(home.ask("marks", json!({})).unwrap()["marks"], marks["marks"]);
    assert_eq!((&marks["marks"][0]["page"], &marks["marks"][0]["release"]), (&json!(null), &release));
    assert!(home.ask("mark", json!({"release":release,"whole":true,"page":1})).is_err());

    for action in ["read", "mark"] {
        for raw in ["0", "2", "bogus", r#"{"file":1,"seconds":0}"#, r#"{"file":1,"page":1}"#] {
            assert!(home.ask(action, json!({"release":release,"place":raw})).is_err(), "{action} {raw}");
        }
        assert!(home.ask(action, json!({"release":release,"page":1,"place":"1"})).is_err());
    }
    assert!(home.ask("read", json!({"release":release,"place":"1","upto":true})).is_err());
    assert_eq!(pages()["done"], false, "a bad link never finishes a chapter");
    let shelf = super::Shelf::open(&home.0.join("home"), &home.0.join("comics").canonicalize().unwrap()).unwrap();
    let facts = shelf.facts().unwrap();
    assert!(facts.iter().any(|f| f.what == "place" && f.value == "1" && f.spot == 0));
    assert!(facts.iter().any(|f| f.what == "mark" && f.spot == 1 && f.value.is_empty()));
    let put = |value: Json| crate::reading::placed(&shelf, &serde_json::to_vec(&value).unwrap());
    assert!(put(json!({"release":release,"place":"2"})).is_err());
    assert!(put(json!({"release":release,"page":1,"place":"1"})).is_err());
    put(json!({"release":release,"place":"1"})).unwrap();
    assert_eq!(crate::reading::places(&shelf).unwrap()[release.as_str().unwrap()][2], true);
    put(json!({"release":release,"page":1})).unwrap();
}
