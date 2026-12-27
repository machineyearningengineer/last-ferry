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

#[test]
fn lookup_choices_only_change_the_fields_you_take() {
    let home = Home::new("lookup-fields");
    home.put("Ash/1.cbz", 1);
    let id = &home.series()["Ash"];
    assert!(home.ask("lookup", json!({"from":"unknown","title":"Ash"})).is_err());
    let about = || home.ask("about", json!({"series":id})).unwrap();
    let initial = about();
    home.ask(
        "correct",
        json!({"series":id,"source":"AniList","creator":"Ember","genres":"Fantasy, Adventure","summary":"A return."}),
    )
    .unwrap();
    let after = about();
    assert_eq!(after["sources"], json!({"creator":"AniList","summary":"AniList","genres":"AniList"}));
    assert_eq!(after["title"], initial["title"]);
    assert_eq!(after["people"], json!(["Ember"]));
    assert_eq!(after["blurb"], "A return.");
    assert_eq!(after["tags"].as_array().unwrap().len(), 2);
    assert!(home.ask("correct", json!({"series":id,"title":"Wrong","genres":"Adventure,,"})).is_err());
    assert_eq!(about(), after);
    home.ask("correct", json!({"series":id,"creator":"","summary":""})).unwrap();
    assert_eq!(about()["sources"], json!({"genres":"AniList"}));
    assert_eq!(about()["people"], initial["people"]);
    assert_eq!(about()["blurb"], initial["blurb"]);
}

#[test]
fn picker_finds_volume_decimal_and_named_special() {
    let home = Home::new("picker");
    home.put("Bay/Volume 2 Chapter 1.5.cbz", 1);
    home.put("Bay/Volume 3 Chapter 15.cbz", 2);
    home.put("Bay/Special - Low tide.cbz", 3);
    let id = &home.series()["Bay"];
    let search = |words| home.ask("shelf", json!({"series":id,"words":words})).unwrap()["works"].clone();
    for words in ["volume 2", "vol. 2", "v2", "1.5", "chapter 1.5"] {
        let result = search(words);
        assert_eq!(result.as_array().unwrap().len(), 1, "{words}");
        assert_eq!(result[0]["number"], "1.5", "{words}");
    }
    for words in ["special", "low tide"] {
        assert!(!search(words).as_array().unwrap().is_empty(), "{words}");
    }
}
