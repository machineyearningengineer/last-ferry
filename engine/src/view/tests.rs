#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use crate::entry::tests::Home;
use serde_json::json;

#[test]
fn a_view_is_kept_changed_and_removed() {
    let home = Home::new("view");
    home.put_with("Ash/1.cbz", 1, Some("<Tags>Horror</Tags>"));
    home.put("Birch/1.cbz", 2);
    home.series();
    let all = || {
        let all = home.ask("views", json!({})).unwrap()["views"].as_array().unwrap().clone();
        all.iter().map(|one| format!("{} {} {}", one["name"], one["where"], one["count"])).collect::<Vec<_>>()
    };
    let made = home.ask("view", json!({ "where": " tag:horror " })).unwrap()["view"].clone();
    // Until you name it, it's called what's in it.
    assert_eq!(all(), [r#""tag:horror" "tag:horror" 1"#]);
    let id = &made["id"];
    home.ask("view", json!({ "id": id, "name": "Scary" })).unwrap();
    home.ask("view", json!({ "where": "is:new", "name": "Next" })).unwrap();
    assert_eq!(all(), [r#""Next" "is:new" 2"#, r#""Scary" "tag:horror" 1"#]);
    assert!(home.ask("view", json!({ "id": id, "off": true })).unwrap()["view"].is_null());
    assert_eq!(all().len(), 1);
    // Saying again what's in it brings it back with its name.
    home.ask("view", json!({ "id": id, "where": "-tag:horror" })).unwrap();
    assert_eq!(all()[1], r#""Scary" "-tag:horror" 1"#);
    let wrong = |told| home.ask("view", told).unwrap_err().to_string();
    assert!(wrong(json!({ "where": "is:good" })).contains("can be new"));
    assert!(wrong(json!({ "where": " " })).contains("What's in it"));
    assert!(wrong(json!({ "name": "x" })).contains("Say `where`"));
    assert!(wrong(json!({ "id": "00".repeat(16), "off": true })).contains("no such view"));
}
