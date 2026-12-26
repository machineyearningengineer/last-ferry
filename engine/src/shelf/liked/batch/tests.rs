use crate::entry::tests::Home;
use serde_json::json;

#[test]
fn batch_restores_every_field_including_tags_that_came_with_a_file() {
    let home = Home::new("batch-undo");
    home.put_with("A/1.cbz", 1, Some("<Tags>Sea</Tags>"));
    home.put("B/1.cbz", 2);
    let ids = home.series();
    let (a, b) = (&ids["A"], &ids["B"]);
    let pile = home.ask("pile", json!({"series":a,"with":b})).unwrap();
    home.ask("rate", json!({"series":a,"as":"loved"})).unwrap();
    home.ask("tag", json!({"series":b,"tag":"Blue"})).unwrap();
    let about = |id| home.ask("about", json!({"series":id})).unwrap();
    let before = [about(a), about(b)];
    let edit = home.ask("batch", json!({"pile":pile["pile"]["id"],"as":"liked","tag":"Sea, Blue"})).unwrap();
    assert_eq!(edit["changed"], 2);
    assert_eq!(about(a)["rating"], "loved");
    assert_eq!(about(b)["rating"], "liked");
    for id in [a, b] {
        assert_eq!(about(id)["tags"].as_array().unwrap().len(), 2);
    }
    let undo = json!({"undo":edit["undo"]});
    home.ask("batch", undo.clone()).unwrap();
    assert_eq!([about(a), about(b)], before);
    assert!(home.ask("batch", undo).is_err());
    let both = format!("{},{},{}", a.as_str().unwrap(), b.as_str().unwrap(), a.as_str().unwrap());
    let edit = home.ask("batch", json!({"series":both,"as":"no","replace":true,"tag":"Sea,Blue","off":true})).unwrap();
    assert_eq!(edit["changed"], 2);
    assert_eq!(about(a)["rating"], "no");
    home.ask("batch", json!({"undo":edit["undo"]})).unwrap();
    assert_eq!([about(a), about(b)], before);
}

#[test]
fn batch_and_undo_cannot_leave_half_a_change_or_overwrite_a_newer_rating() {
    let home = Home::new("batch-atomic");
    home.put("A/1.cbz", 1);
    home.put("B/1.cbz", 2);
    let ids = home.series();
    let (a, b) = (&ids["A"], &ids["B"]);
    let both = format!("{},{}", a.as_str().unwrap(), b.as_str().unwrap());
    let rating = |id| home.ask("about", json!({"series":id})).unwrap()["rating"].clone();
    assert!(home.ask("batch", json!({"series":format!("{both},00"),"as":"loved"})).is_err());
    assert!(rating(a).is_null());
    let edit = home.ask("batch", json!({"series":both,"as":"liked"})).unwrap();
    let same = home.ask("batch", json!({"series":both,"as":"no"})).unwrap();
    assert_eq!(same["undo"], "");
    home.ask("rate", json!({"series":b,"as":"loved"})).unwrap();
    assert!(home.ask("batch", json!({"undo":edit["undo"]})).is_err());
    assert_eq!(rating(a), "liked");
    assert_eq!(rating(b), "loved");
}
