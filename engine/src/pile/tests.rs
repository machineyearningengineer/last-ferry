use super::*;
use crate::entry::tests::Home;

impl Home {
    fn piles(&self) -> Vec<String> {
        let all = self.ask("piles", json!({})).unwrap();
        let one = |one: &Value| format!("{} {}", one["title"].as_str().unwrap(), one["count"]);
        all["piles"].as_array().unwrap().iter().map(one).collect()
    }
    fn refused(&self, name: &str, told: Value) -> String {
        self.ask(name, told).unwrap_err().to_string()
    }
}
fn inside(pile: &Value) -> Vec<&str> {
    pile["comics"].as_array().unwrap().iter().map(|one| one["title"].as_str().unwrap()).collect()
}

#[test]
fn put_together_moved_and_taken_apart() {
    let home = Home::new("piles");
    for (n, name) in ["Ash", "Bee", "Cob"].iter().enumerate() {
        home.put(&format!("{name}/1.cbz"), n as u8 + 1);
    }
    let all = home.series();
    let [ash, bee, cob] = ["Ash", "Bee", "Cob"].map(|name| all[name].clone());
    assert!(home.piles().is_empty());
    let made = home.ask("pile", json!({ "series": ash, "with": bee })).unwrap();
    let id = made["pile"]["id"].clone();
    assert_eq!(inside(&made["pile"]), ["Ash", "Bee"]);
    assert_eq!(made["pile"]["covers"].as_array().unwrap().len(), 2);
    assert_eq!(home.piles(), ["Ash and Bee 2"]);

    let now = home.ask("put", json!({ "series": cob, "pile": id, "before": bee })).unwrap();
    assert_eq!(inside(&now["pile"]), ["Ash", "Cob", "Bee"]);
    assert_eq!(home.piles(), ["Ash and 2 more 3"]);
    let first = now["pile"]["covers"][0].clone();
    let worn =
        home.ask("pile", json!({ "id": id, "name": " Rainy days ", "note": "For the train", "cover": cob })).unwrap();
    assert_ne!(worn["pile"]["covers"][0], first);
    assert_eq!([&worn["pile"]["name"], &worn["pile"]["note"]], ["Rainy days", "For the train"]);

    // Out of one and onto another moves it. From the shelf it's in both.
    let other = home.ask("pile", json!({ "name": "Later" })).unwrap()["pile"]["id"].clone();
    let moved = home.ask("put", json!({ "series": cob, "pile": other, "from": id })).unwrap();
    assert_eq!([inside(&moved["pile"]), inside(&moved["from"])], [vec!["Cob"], vec!["Ash", "Bee"]]);
    home.ask("put", json!({ "series": ash, "pile": other })).unwrap();
    let with = home.ask("piles", json!({ "series": ash })).unwrap();
    assert_eq!(with["piles"].as_array().unwrap().len(), 2);

    // Removing one leaves the comics, and it comes back as it was.
    assert_eq!(home.ask("pile", json!({ "id": id, "off": true })).unwrap()["removed"], true);
    assert_eq!(home.piles(), ["Later 2"]);
    assert_eq!(home.series().len(), 3);
    assert!(home.refused("put", json!({ "series": bee, "pile": id })).contains("--back"));
    let back = home.ask("pile", json!({ "id": id, "back": true })).unwrap();
    assert_eq!((inside(&back["pile"]), &back["pile"]["name"]), (vec!["Ash", "Bee"], &json!("Rainy days")));

    // A comic that's gone from the folder is still in the pile, and can be taken off it.
    std::fs::remove_dir_all(home.0.join("comics/Ash")).unwrap();
    home.series();
    let now = home.ask("piles", json!({ "id": id })).unwrap();
    assert_eq!((inside(&now["pile"]), &now["pile"]["here"]), (vec!["Ash", "Bee"], &json!(1)));
    let number = now["pile"]["comics"][0]["number"].clone();
    let now = home.ask("put", json!({ "from": id, "number": number })).unwrap();
    assert_eq!((inside(&now["from"]), &now["pile"]), (vec!["Bee"], &Value::Null));
}

#[test]
fn what_it_cant_do_it_says() {
    let home = Home::new("piles-wrong");
    home.put("Ash/1.cbz", 1);
    let ash = home.series()["Ash"].clone();
    for (name, told, says) in [
        ("pile", json!({}), "Give it a `name`"),
        ("pile", json!({ "series": ash, "with": ash }), "two different comics"),
        ("pile", json!({ "name": "  " }), "Give it a `name`"),
        ("pile", json!({ "off": true }), "Say which pile"),
        ("pile", json!({ "id": "00" }), "isn't from `piles`"),
        ("pile", json!({ "id": "00".repeat(16) }), "no such pile"),
        ("put", json!({ "series": ash }), "Say which `pile`"),
        ("put", json!({ "series": "zz", "pile": "00".repeat(16) }), "isn't from the list of series"),
    ] {
        let said = home.refused(name, told);
        assert!(said.contains(says), "{said}");
    }
    let id = home.ask("pile", json!({ "name": "Mine" })).unwrap()["pile"]["id"].clone();
    assert!(home.refused("put", json!({ "series": ash, "from": id })).contains("isn't in that pile"));
    assert!(home.refused("pile", json!({ "id": id, "cover": ash })).contains("isn't in this pile"));
}
