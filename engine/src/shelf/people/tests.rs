use super::super::sift::tests::titles;
use super::*;
use crate::entry::tests::Home;
use serde_json::json;

#[test]
fn each_person_has_the_part_of_your_shelf_thats_on_theirs() {
    let home = Home::new("people");
    home.put("Ash/1.cbz", 1);
    home.put("Birch/1.cbz", 2);
    home.put("Cedar/1.cbz", 3);
    let _ = home.series();
    let shelf = Shelf::open(&home.0.join("home"), &home.0.join("comics").canonicalize().unwrap()).unwrap();
    assert!(home.ask("people", json!({})).unwrap()["people"].as_array().unwrap().is_empty());
    // They signed their own copies of what you have, so it goes by the pages.
    let pages = |title: &str| {
        let sql = "select w.same from work w join series s on s.id = w.part where s.title = ?";
        let same = shelf.db.one(sql, [title], |r| r.get::<_, [u8; 32]>(0)).unwrap().unwrap();
        let theirs = Print::of(title.as_bytes());
        shelf.set_twin(&theirs, &Print::from_bytes(same)).unwrap();
        theirs
    };
    let (ash, birch, gone) = (pages("Ash"), pages("Birch"), Print::of(b"never seen"));
    let (ann, ben) = ("a".repeat(64), "b".repeat(64));
    shelf.heard_from(&ann, "Ann’s attic", 5).unwrap();
    shelf.heard_from(&ben, "Ben", 6).unwrap();
    shelf.lists(&ann, "one", &[ash, birch, gone]).unwrap();
    shelf.lists(&ben, "one", &[birch]).unwrap();
    let all = home.ask("people", json!({})).unwrap();
    let told = |n: usize| (all["people"][n]["where"].as_str().unwrap(), all["people"][n]["count"].as_u64().unwrap());
    assert_eq!((told(0), told(1)), ((r#"from:"Ann’s attic""#, 2), ("from:Ben", 1)));
    let is = |says: &str| titles(&home, json!({ "where": says })).join(" ");
    assert_eq!(
        [is(told(0).0), is("from:ben"), is("-from:ben"), is("from:nobody")],
        ["Ash Birch", "Birch", "Ash Cedar", ""]
    );
    shelf.lists(&ann, "two", &[birch]).unwrap();
    assert!(shelf.unique_to(&ann, "one").unwrap().contains(&ash));
    assert!(!shelf.unique_to(&ann, "one").unwrap().contains(&birch));
    shelf.lists(&ann, "one", &[ash]).unwrap();
    assert_eq!(is(told(0).0), "Ash Birch");
    shelf.lists(&ann, "two", &[]).unwrap();
    // What they took off their shelf is off here too, and two people with one name are told apart.
    shelf.lists(&ann, "one", &[ash]).unwrap();
    shelf.heard_from(&ann, "Ben", 7).unwrap();
    let all = home.ask("people", json!({})).unwrap();
    assert_eq!(is(all["people"][0]["where"].as_str().unwrap()), "Ash");
    assert_eq!(is("from:ben"), "Ash Birch");
}
