use super::*;

#[test]
fn remembering_the_same_long_title_updates_the_saved_spelling() {
    let home = Home::new("long-title");
    for name in ["a".repeat(501), "é".repeat(251)] {
        let first = home.say(json!({"title": name}));
        let again = home.say(json!({"title": name, "upto":"1"}));
        assert_eq!(first["id"], again["id"]);
        assert_eq!(again["did"], "changed");
    }
    assert_eq!(home.titles(json!({})).len(), 2);
}

#[test]
fn empty_answers_explain_which_list_is_empty() {
    let home = Home::new("empty-answer");
    let answer = |args| home.answer("remembered", args).unwrap().text;
    assert_eq!(answer(json!({})), "Nothing yet. `ferry remember --title` adds something");
    assert_eq!(answer(json!({"off":true})), "You haven't removed any");
    let id = home.say(json!({"title":"Rain"}))["id"].clone();
    home.say(json!({"id":id, "off":true}));
    assert_eq!(answer(json!({"off":true,"words":"Starlight"})), "No removed titles match");
    assert!(answer(json!({"off":true})).ends_with("That's everything"));
}

#[test]
fn links_and_series_associations_count_as_changes() {
    let home = Home::new("last-change");
    home.put("Cloud/1.cbz", 1);
    let series = home.series()["Cloud"].clone();
    let a = home.say(json!({"title":"Alpha"}))["id"].clone();
    let b = home.say(json!({"title":"Beta"}))["id"].clone();
    let order = || home.titles(json!({}));
    assert_eq!(order(), ["Beta", "Alpha"]);
    home.say(json!({"id":a, "link":"myapp:1"}));
    assert_eq!(order(), ["Alpha", "Beta"]);
    home.say(json!({"id":b, "series":series}));
    assert_eq!(order(), ["Beta", "Alpha"]);
    home.say(json!({"id":a, "link":"myapp:"}));
    assert_eq!(order(), ["Alpha", "Beta"]);
    home.say(json!({"id":b, "not":series}));
    assert_eq!(order(), ["Beta", "Alpha"]);
}

#[test]
fn a_seventeenth_folder_cannot_take_a_slot_from_another_folder() {
    let home = Home::new("full-slots");
    for i in 0..17 {
        home.put(&format!("{i}/Same/1.cbz"), i);
    }
    home.ask("look", json!({})).unwrap();
    let all = home.ask("series", json!({})).unwrap();
    let rows = all["series"].as_array().unwrap();
    assert_eq!(rows.len(), 17);
    assert!(rows.iter().all(|one| one["title"] == "Same"));
    let id = home.say(json!({"title":"Same", "upto":"1"}))["id"].clone();
    for one in &rows[..16] {
        home.say(json!({"id":id, "series":one["id"]}));
    }
    let read = || home.ask("remembered", json!({})).unwrap();
    let before = read();
    assert_eq!(before["remembered"][0]["series"].as_array().unwrap().len(), 16);
    for what in ["not", "series"] {
        let err = home.wrong(json!({"id":id, what:rows[16]["id"],"upto":"9"}));
        assert!(err.contains("16"), "{err}");
        assert_eq!(read(), before);
    }
    home.say(json!({"id":id,"not":rows[15]["id"]}));
    assert_eq!(read()["remembered"][0]["series"].as_array().unwrap().len(), 15);
}
