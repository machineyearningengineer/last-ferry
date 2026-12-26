use serde_json::json;

#[test]
fn a_second_library_restores_the_readers_changes_before_the_files_arrive() {
    use crate::entry::tests::Home;
    let (one, two) = (Home::new("full-out"), Home::new("full-in"));
    let stock = |home: &Home| {
        home.put("Ash/1.cbz", 1);
        home.put("Bee/1.cbz", 2);
        home.series()
    };
    let ids = stock(&one);
    let (ash, bee) = (&ids["Ash"], &ids["Bee"]);
    let release = &one.ask("shelf", json!({"series":ash})).unwrap()["works"][0]["release"];
    one.ask("correct", json!({"series":ash,"title":"Autumn","creator":"Ember","summary":"A return.","genres":"Rain"}))
        .unwrap();
    one.ask("correct", json!({"release":release,"title":"Evening","number":"4.5"})).unwrap();
    one.ask("rate", json!({"series":ash,"as":"loved"})).unwrap();
    one.ask("read", json!({"release":release,"page":1})).unwrap();
    one.ask("mark", json!({"release":release,"page":1})).unwrap();
    one.ask("view", json!({"name":"Weather","where":"tag:rain"})).unwrap();
    let id = &one.ask("pile", json!({"series":ash,"with":bee})).unwrap()["pile"]["id"];
    one.ask("pile", json!({"id":id,"name":"Later","note":"For the train","cover":bee})).unwrap();
    let file = one.0.join("everything.json");
    one.ask("export", json!({"file":file})).unwrap();
    let load = || two.ask("import", json!({"file":file})).unwrap();
    assert_ne!(load()["new"], 0);
    assert_eq!(load()["new"], 0);
    assert_eq!(stock(&two)["Autumn"], *ash);
    // Each device signs its own release of the same pages.
    let local = &two.ask("shelf", json!({"series":ash})).unwrap()["works"][0]["release"];
    let pages = two.ask("pages", json!({"release":local})).unwrap();
    assert_eq!(pages["marks"], json!([1]));
    assert_eq!(pages["page"], 1);
    assert_eq!(pages["name"], "Evening");
    assert_eq!(pages["number"], "4.5");
    for action in ["views", "tags"] {
        assert_eq!(one.ask(action, json!({})).unwrap(), two.ask(action, json!({})).unwrap());
    }
    let pile = |home: &Home| home.ask("piles", json!({"id":id})).unwrap()["pile"].clone();
    let (before, after) = (pile(&one), pile(&two));
    for field in ["name", "note", "count", "covers"] {
        assert_eq!(before[field], after[field]);
    }
    let comics = after["comics"].as_array().unwrap();
    assert_eq!([&comics[0]["title"], &comics[1]["title"]], ["Autumn", "Bee"]);
    let series = &two.ask("series", json!({"where":"tag:rain"})).unwrap()["series"][0];
    assert_eq!(series["id"], *ash);
    assert_eq!(series["rating"], "loved");
}
