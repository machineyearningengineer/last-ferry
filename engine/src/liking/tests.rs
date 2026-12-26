#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use crate::entry::tests::Home;
use serde_json::{Value, json};

fn tags(home: &Home, id: &Value) -> Vec<String> {
    let about = home.ask("about", json!({ "series": id })).unwrap();
    about["tags"].as_array().unwrap().iter().map(|tag| tag.as_str().unwrap().into()).collect()
}
fn all(home: &Home) -> Vec<(String, u64)> {
    let all = home.ask("tags", json!({})).unwrap();
    let row = |one: &Value| (one["tag"].as_str().unwrap().into(), one["count"].as_u64().unwrap());
    all["tags"].as_array().unwrap().iter().map(row).collect()
}
fn found(home: &Home, words: &str) -> Vec<String> {
    let all = home.ask("find", json!({ "words": words })).unwrap();
    let guess = all["guess"].as_bool().unwrap();
    let row = |one: &Value| one["title"].as_str().unwrap().into();
    all["series"].as_array().unwrap().iter().filter(|_| !guess).map(row).collect()
}

#[test]
fn you_say_whether_you_liked_it() {
    let home = Home::new("rate");
    home.put("Ash/1.cbz", 1);
    let id = &home.series()["Ash"];
    let is = || home.ask("about", json!({ "series": id })).unwrap()["rating"].clone();
    assert_eq!(is(), Value::Null);
    for (says, then) in
        [("loved", json!("loved")), ("no", json!("no")), ("none", Value::Null), ("liked", json!("liked"))]
    {
        home.ask("rate", json!({ "series": id, "as": says })).unwrap();
        assert_eq!(is(), then);
    }
    assert_eq!(home.ask("series", json!({})).unwrap()["series"][0]["rating"], "liked");
    assert!(home.ask("rate", json!({ "series": id, "as": "10" })).is_err());
}

#[test]
fn your_tags_and_the_ones_it_came_with() {
    let home = Home::new("tags");
    home.put_with("Ash/1.cbz", 1, Some("<Tags>Horror, Drama</Tags>"));
    home.put("Birch/1.cbz", 2);
    let ids = home.series();
    let (ash, birch) = (&ids["Ash"], &ids["Birch"]);
    let both = format!("{},{}", ash.as_str().unwrap(), birch.as_str().unwrap());
    // It says who had it changed, so Undo leaves the others alone.
    let told = home.ask("tag", json!({ "series": both, "tag": " horror " })).unwrap();
    assert_eq!(told["changed"], json!([birch]));
    assert_eq!((tags(&home, ash), tags(&home, birch)), (vec!["Drama".into(), "Horror".into()], vec!["horror".into()]));
    assert_eq!(all(&home), [("Horror".into(), 2), ("Drama".into(), 1)]);
    assert_eq!(found(&home, "horror").len(), 2);

    // Several at once, and yours first.
    home.ask("tag", json!({ "series": ash, "tag": "Zombies, rainy  days" })).unwrap();
    assert_eq!(tags(&home, ash), ["rainy days", "Zombies", "Drama", "Horror"]);
    assert_eq!(found(&home, "rainy"), ["Ash"]);

    // One the comic came with goes too, though its file still says it, and it can come back.
    home.ask("tag", json!({ "series": ash, "tag": "horror", "off": true })).unwrap();
    assert_eq!(tags(&home, ash), ["rainy days", "Zombies", "Drama"]);
    assert_eq!((found(&home, "horror"), all(&home)[0].1), (vec!["Birch".to_string()], 1));
    home.ask("look", json!({ "again": true })).unwrap();
    assert_eq!(tags(&home, ash).len(), 3, "reading the file again put it back");
    home.ask("tag", json!({ "series": birch, "tag": "HORROR", "off": true })).unwrap();
    assert!(tags(&home, birch).is_empty() && found(&home, "horror").is_empty());
    assert_eq!(home.ask("tag", json!({ "series": ash, "tag": "Horror" })).unwrap()["changed"], json!([ash]));
    assert_eq!(found(&home, "horror"), ["Ash"]);

    let wrong = |told| home.ask("tag", told).unwrap_err().to_string();
    assert_eq!(wrong(json!({ "series": ash, "tag": " , " })), "Which tag?");
    assert!(wrong(json!({ "series": ash, "tag": "?!" })).contains("few words"));
    assert!(wrong(json!({ "series": "00", "tag": "a" })).contains("isn't from the list"));
    assert!(wrong(json!({ "tag": "a" })).contains("which `pile`"));
}

#[test]
fn a_file_that_says_it_later_changes_nothing_you_said() {
    let home = Home::new("later");
    home.put_with("Ash/1.cbz", 1, Some("<Tags>Horror</Tags>"));
    let ash = &home.series()["Ash"];
    home.ask("tag", json!({ "series": ash, "tag": "horror", "off": true })).unwrap();
    home.ask("tag", json!({ "series": ash, "tag": "Drama" })).unwrap();
    // Nothing says it any more, and then a new chapter does.
    home.put("Ash/2.cbz", 2);
    std::fs::remove_file(home.0.join("comics/Ash/1.cbz")).unwrap();
    home.ask("look", json!({})).unwrap();
    assert_eq!(tags(&home, ash), ["Drama"], "it was on the chapter that went");
    home.put_with("Ash/3.cbz", 3, Some("<Tags>Horror, drama</Tags>"));
    home.ask("look", json!({})).unwrap();
    assert_eq!(tags(&home, ash), ["Drama"]);
    assert!(found(&home, "horror").is_empty());
}

#[test]
fn everything_in_a_pile() {
    let home = Home::new("tag-pile");
    ["Ash", "Birch", "Cedar"].iter().zip(1..).for_each(|(name, n)| home.put(&format!("{name}/1.cbz"), n));
    let ids = home.series();
    let made = home.ask("pile", json!({ "series": ids["Ash"], "with": ids["Birch"] })).unwrap();
    home.ask("tag", json!({ "pile": made["pile"]["id"], "tag": "Rainy" })).unwrap();
    assert_eq!(all(&home), [("Rainy".into(), 2)]);
    assert!(tags(&home, &ids["Cedar"]).is_empty());
    // The pile says which tags are on everything in it.
    let shared = || home.ask("piles", json!({ "id": made["pile"]["id"] })).unwrap()["pile"]["tags"].clone();
    home.ask("tag", json!({ "series": ids["Ash"], "tag": "Slow" })).unwrap();
    assert_eq!(shared(), json!(["Rainy"]));
    home.ask("tag", json!({ "series": ids["Birch"], "tag": "slow" })).unwrap();
    assert_eq!(shared(), json!(["Rainy", "Slow"]));
}

#[test]
fn confirmations_name_the_series_and_the_rating_or_tag() {
    let home = Home::new("confirm-liking");
    home.put("Ash/1.cbz", 1);
    let id = &home.series()["Ash"];
    let rating = home.answer("rate", json!({"series":id,"as":"loved"})).unwrap();
    assert!(rating.text.contains("Ash") && rating.text.contains("you loved it"), "{}", rating.text);
    let tag = home.answer("tag", json!({"series":id,"tag":", rain, ,"})).unwrap();
    assert_eq!(tag.text, "rain is on Ash");
    assert_eq!(tag.data["changed"], json!([id]));
}
