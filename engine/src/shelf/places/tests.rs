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
