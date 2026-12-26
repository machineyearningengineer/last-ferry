//! The list that any app can write, and the one that Ferry does.
use super::*;

fn list(things: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({ "ferry": "list", "version": 1, "from": "My reader", "things": things })).unwrap()
}
fn facts(all: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({ "ferry": "list", "version": 1, "facts": all })).unwrap()
}

#[test]
fn the_schema_says_what_is_read() {
    let schema: Value = serde_json::from_str(include_str!("../../../../spec/list.schema.json")).unwrap();
    let home = Home::new("schema");
    for (n, one) in schema["examples"].as_array().unwrap().iter().enumerate() {
        let said =
            home.ask("import", json!({ "file": home.file(&format!("{n}"), one.to_string().as_bytes()) })).unwrap();
        assert_eq!(
            (&said["left"], &said["new"]),
            (&json!(0), &json!(one["things"].as_array().unwrap().len())),
            "{said}"
        );
    }
    let thing = &schema["properties"]["things"]["items"]["properties"];
    assert_eq!(thing["state"]["enum"].as_array().unwrap()[1..], STATES);
    let names: Vec<_> = thing.as_object().unwrap().keys().cloned().collect();
    assert_eq!(names, ["title", "kind", "links", "state", "upto", "began", "ended", "score", "note"]);
}
#[test]
fn any_app_can_write_one() {
    let home = Home::new("open");
    let all = list(json!([
        { "title": "Mars Mail", "kind": "comic", "upto": 43, "score": 80, "note": "good", "colour": "red" },
        { "title": "Night Train", "kind": "film", "links": ["imdb:tt1"], "state": "finished", "ended": "2020" },
        { "title": "No kind" }, { "kind": "comic" }, { "title": "Odd", "kind": "comic", "state": "sort of" }, { "title": 4 }, 7
    ]));
    let said = home.ask("import", json!({ "file": home.file("a", &all) })).unwrap();
    assert_eq!(
        (counts(&said), &said["from"], &said["left"], &said["scores"], &said["notes"]),
        ([3, 0, 0, 0], &json!("My reader"), &json!(4), &json!(1), &json!(1))
    );
    assert_eq!(
        (&said["parts"], &home.one("mars")["upto"], &home.one("odd")["state"]),
        (&json!(1), &json!("43"), &Value::Null)
    );
    assert_eq!(home.one("mars")["score"], "80/100");
    home.import(&list(json!([{ "title": "Mars Mail", "kind": "comic", "score": 10 }])));
    assert_eq!(home.one("mars")["score"], "80/100");
    // It gave no link, and it's still the same one. Removed, it stays so.
    assert_eq!(home.import(&all), [0, 0, 3, 0]);
    home.ask("remember", json!({ "id": home.one("mars")["id"], "off": true })).unwrap();
    assert_eq!(home.import(&all), [0, 0, 2, 1]);
    for (raw, says) in [
        (json!({ "ferry": "list", "version": 2, "things": [] }), "newer"),
        (json!({ "ferry": "list", "version": 1 }), "things"),
        (json!({ "ferry": "list", "version": 1, "things": 4 }), "written right"),
    ] {
        let why =
            home.ask("import", json!({ "file": home.file("x", raw.to_string().as_bytes()) })).unwrap_err().to_string();
        assert!(why.contains(says), "{why}");
    }
}
#[test]
fn a_mistake_is_said_where_it_is() {
    let home = Home::new("comma");
    let why =
        |raw: &str| home.ask("import", json!({ "file": home.file("x", raw.as_bytes()) })).unwrap_err().to_string();
    assert!(why("{\"ferry\": \"list\",\n \"version\": 1,\n \"things\": [{},]}").contains("line 3"));
    // One line that's far too long, and far too many of them.
    let long = list(
        json!([{ "title": "Long", "kind": "comic", "note": "x".repeat(70_000) }, { "title": "A", "kind": "comic" }]),
    );
    let said = home.ask("import", json!({ "file": home.file("a", &long) })).unwrap();
    assert_eq!((&said["new"], &said["left"]), (&json!(1), &json!(1)));
    let zeros = format!("{{\"ferry\":\"list\",\"version\":1,\"things\":[0{}]}}", ",0".repeat(300_000));
    assert!(why(&zeros).contains("more in it"));
    // No facts is no reason to forget the rest.
    let none = json!({ "ferry": "list", "version": 1, "facts": [], "things": [{ "title": "B", "kind": "comic" }] });
    assert_eq!(home.import(none.to_string().as_bytes()), [1, 0, 0, 0]);
}
#[test]
fn a_file_of_your_own_changes_nothing_you_did_since() {
    let (home, new) = (Home::new("mine"), Home::new("bare"));
    let say = |told: Value| home.ask("remember", told).unwrap();
    // Two that turned out to be one. The older half says it's finished.
    say(json!({ "title": "Mars", "link": "x:1", "state": "finished", "upto": "90" }));
    let id = say(json!({ "title": "Mars Two", "link": "y:1", "state": "reading", "upto": "40" }))["id"].clone();
    say(json!({ "id": id, "link": "x:1" }));
    let was = home.one("mars two");
    let at = home.0.join("mine.json");
    home.ask("export", json!({ "file": at })).unwrap();
    assert_eq!(home.ask("import", json!({ "file": at })).unwrap()["new"], 0);
    assert_eq!(home.one("mars two"), was);
    // Somewhere bare it's all there, and a second time it's there already.
    assert!(new.ask("import", json!({ "file": at })).unwrap()["new"].as_u64().unwrap() > 0);
    assert_eq!(
        (new.one("mars two")["upto"].clone(), new.one("mars two")["state"].clone()),
        (json!("40"), json!("reading"))
    );
    assert_eq!(new.ask("import", json!({ "file": at })).unwrap()["new"], 0);
    // What's removed here is said to be, and what can't be read is too.
    new.ask("remember", json!({ "id": new.one("mars two")["id"], "off": true })).unwrap();
    assert_eq!(new.ask("import", json!({ "file": at })).unwrap()["removed"], 1);
    let id = hex(&[9; 16]);
    let bad = facts(json!([[id, "entry", 0, "Comic Book", 1], [id, "title", 0, "Bad", 1]]));
    assert_eq!(new.ask("import", json!({ "file": new.file("b", &bad) })).unwrap()["left"], 1);
}
#[test]
fn a_file_says_what_it_would_hide() {
    let hide = facts(json!([[hex(b"private"), "private", 4, "1", 9], [hex(&[1; 32]), "private", 4, "name", 9]]));
    let home = Home::new("hide");
    assert_eq!(home.ask("import", json!({ "file": home.file("a", &hide), "try": true })).unwrap()["private"], 1);
}
#[test]
fn a_file_only_ever_adds() {
    let home = Home::new("adds");
    home.import(xml("40", "Reading").as_bytes());
    let (id, page) = (home.one("mars")["id"].clone(), [7u8; 32]);
    let fact = |what: &str, spot, value: &str, at| Fact {
        about: page.to_vec(),
        what: what.into(),
        spot,
        value: value.into(),
        at,
    };
    home.shelf().hear(&[fact("place", 0, "9", 5), fact("mark", 3, "", 6), fact("done", 0, "1", 5)]).unwrap();
    let before = home.shelf().facts().unwrap();
    let bad = facts(json!([
        [id, "off", 0, "1", 900],
        [id, "upto", 0, "1", 900_000],
        [id, "title", 0, "Mine now", 900],
        [id, "joined", 16, "1", 900],
        [hex(&page), "is", 16, "1", 900],
        [hex(&page), "place", 0, "", 900],
        [hex(&page), "place", 0, "2", 900],
        [hex(&page), "done", 0, "", 900],
        [hex(&page), "mark", 3, "1", 2],
        [hex(&page), "mark", -1, "1", 9],
        [hex(b"later"), "place", 0, "-5", 9],
        [hex(b"later"), "place", 0, "x", 9]
    ]));
    for only in [true, false] {
        let said = home.ask("import", json!({ "file": home.file("bad", &bad), "try": only })).unwrap();
        assert_eq!(said["new"], 0, "{said}");
    }
    assert_eq!(home.shelf().facts().unwrap(), before);
    // Further on is fine, and so is a mark you put back later.
    let good = facts(json!([
        [hex(&page), "place", 0, "12", 900],
        [hex(&page), "mark", 3, "1", 900],
        [id, "entry", 0, "comic", 1],
        [id, "title", 0, "Mars Mail & Co", 1],
        [id, "upto", 0, "44", 1]
    ]));
    assert_eq!(home.ask("import", json!({ "file": home.file("good", &good) })).unwrap()["new"], 3);
    assert_eq!(home.one("mars")["upto"], "44");
}
#[test]
fn a_clock_that_was_ahead_wins_once() {
    let (home, page) = (Home::new("ahead"), [7u8; 32]);
    let ahead = facts(json!([[hex(&page), "place", 0, "5", 1i64 << 52]]));
    assert_eq!(home.ask("import", json!({ "file": home.file("a", &ahead) })).unwrap()["new"], 1);
    let (shelf, at) = (home.shelf(), home.shelf().tick().unwrap());
    shelf.hear(&[Fact { about: page.to_vec(), what: "place".into(), spot: 0, value: "3".into(), at }]).unwrap();
    assert_eq!(home.ask("import", json!({ "file": home.file("a", &ahead) })).unwrap()["new"], 0);
    assert!(shelf.facts().unwrap().iter().all(|fact| fact.value == "3" && fact.at < 1 << 42));
}
#[test]
fn ten_thousand_with_one_link_are_quick() {
    let home = Home::new("many");
    let one = |n: u32| {
        let id = hex(&u128::from(n).to_be_bytes());
        [
            json!([id, "entry", 0, "comic", 1]),
            json!([id, "title", 0, "Mars", 1]),
            json!([id, "link", spot("x:1"), "x:1", 1]),
        ]
    };
    let all = facts(json!((0..10_000).flat_map(one).collect::<Vec<_>>()));
    home.ask("import", json!({ "file": home.file("a", &all) })).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(home.shelf().entries().unwrap().len(), 1);
    assert!(start.elapsed().as_secs() < 3, "it took {:?}", start.elapsed());
}
