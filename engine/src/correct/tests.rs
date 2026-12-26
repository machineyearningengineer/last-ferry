use crate::entry::tests::Home;
use serde_json::json;

#[test]
fn corrections_change_reading_order_but_not_the_files_or_the_release() {
    let home = Home::new("your-corrections");
    home.put("Ash/1.cbz", 1);
    home.put("Ash/2.cbz", 2);
    let id = &home.series()["Ash"];
    let works = || home.ask("shelf", json!({"series":id})).unwrap()["works"].clone();
    let before = works();
    let file = home.0.join("comics/Ash/1.cbz");
    let untouched = std::fs::read(&file).unwrap();
    let first = &before[0]["release"];
    home.ask("correct", json!({"series":id,"title":"Autumn"})).unwrap();
    assert_eq!(home.series()["Autumn"], *id);
    assert_eq!(home.ask("find", json!({"words":"autumn"})).unwrap()["series"][0]["id"], *id);
    home.ask("correct", json!({"release":first,"title":"Evening","number":"4.5"})).unwrap();
    let after = works();
    assert_eq!(after[1]["release"], *first);
    assert_eq!(after[1]["label"], "Chapter 4.5");
    assert_eq!(after[1]["name"], "Evening");
    assert_eq!(after[0]["number"], "2");
    for words in ["evening", "4.5"] {
        let result = home.ask("shelf", json!({"series":id, "words":words})).unwrap();
        assert_eq!(result["works"][0]["release"], *first);
    }
    assert_eq!(std::fs::read(file).unwrap(), untouched);
    for number in ["1.0001", "12xxx", "-2", "1.", "1000000"] {
        assert!(home.ask("correct", json!({"release":first,"number":number})).is_err());
    }
    home.ask("correct", json!({"release":first,"number":"2"})).unwrap();
    assert_eq!(works().as_array().unwrap().len(), 2);
    home.ask("correct", json!({"release":first,"reset":true})).unwrap();
    home.ask("correct", json!({"series":id,"reset":true})).unwrap();
    assert_eq!(home.series()["Ash"], *id);
    assert_eq!(works(), before);
}
