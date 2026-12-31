//! One place for a story: from a list, to what's here, to another copy of it and to a server.
use super::*;

impl Home {
    fn tide(&self) -> BTreeMap<String, Value> {
        for n in 1..=5 {
            self.put(&format!("Tide/Chapter {n}.cbz"), n);
        }
        for n in 1..=7 {
            self.put(&format!("Other Tide/Chapter {n}.cbz"), 50 + n);
        }
        self.series()
    }
    fn brings(&self, things: Value) -> Value {
        let at = self.0.join("list");
        let list = json!({ "ferry": "list", "version": 1, "from": "My reader", "things": things });
        std::fs::write(&at, list.to_string()).unwrap();
        self.ask("import", json!({ "file": at })).unwrap()
    }
    /// How many are read, and the number of the next.
    fn now(&self, series: &Value) -> (u64, Value) {
        let all = self.ask("about", json!({ "series": series })).unwrap();
        (all["read"].as_u64().unwrap(), all["now"]["number"].clone())
    }
    fn away(&self) -> Value {
        self.ask("remembered", json!({ "away": true })).unwrap()["all"].clone()
    }
}

#[test]
fn an_import_carries_your_place_into_what_you_link_and_back_out() {
    let home = Home::new("carries");
    let all = home.tide();
    home.brings(
        json!([{ "title": "Tide", "kind": "comic", "upto": 3 }, { "title": "Not Here", "kind": "comic", "upto": 9 }]),
    );
    // A name alone is only a question.
    assert_eq!((home.away(), home.now(&all["Tide"])), (json!(1), (0, Value::Null)));
    let whose = home.ask("whose", json!({ "series": all["Tide"] })).unwrap();
    assert_eq!((&whose["is"], &whose["maybe"]["upto"]), (&Value::Null, &json!("3")));
    let id = &whose["maybe"]["id"];
    let is = home.ask("whose", json!({ "series": all["Tide"], "id": id })).unwrap();
    assert_eq!((&is["is"]["title"], &is["maybe"]), (&json!("Tide"), &Value::Null));
    assert_eq!((home.away(), home.now(&all["Tide"])), (json!(1), (3, json!("4"))));

    // The same story under another name starts at the same place, and can be let go of again.
    home.ask("remember", json!({ "series": all["Other Tide"], "other": all["Tide"] })).unwrap();
    assert_eq!(home.now(&all["Other Tide"]), (3, json!("4")));
    assert!(home.ask("remember", json!({ "series": all["Tide"], "other": all["Tide"] })).is_err());
    let no = home.ask("whose", json!({ "series": all["Other Tide"], "not": id })).unwrap();
    assert_eq!((&no["is"], &no["maybe"]), (&Value::Null, &Value::Null));
    assert_eq!([home.now(&all["Other Tide"]), home.now(&all["Tide"])], [(0, Value::Null), (3, json!("4"))]);

    // A further list moves it on.
    home.brings(json!([{ "title": "Tide", "kind": "comic", "upto": 4, "links": ["anilist:7"] }]));
}

#[test]
fn two_places_in_one_story_come_to_the_furthest() {
    let home = Home::new("furthest");
    let all = home.tide();
    home.say(json!({ "title": "Tide", "upto": "2", "series": all["Tide"] }));
    home.say(json!({ "title": "Other Tide", "upto": "5", "series": all["Other Tide"] }));
    home.ask("remember", json!({ "series": all["Other Tide"], "other": all["Tide"] })).unwrap();
    assert_eq!([home.now(&all["Tide"]), home.now(&all["Other Tide"])], [(5, Value::Null), (5, json!("6"))]);
}

#[test]
fn a_mistake_put_right_leaves_nothing_behind() {
    let home = Home::new("mistake");
    let all = home.tide();
    let [wrong, right] = [("Wrong", "5"), ("Right", "1")]
        .map(|(title, upto)| home.say(json!({ "title": title, "upto": upto }))["id"].clone());
    home.ask("whose", json!({ "series": all["Tide"], "id": wrong })).unwrap();
    assert_eq!(home.now(&all["Tide"]).0, 5);
    home.ask("whose", json!({ "series": all["Tide"], "id": right })).unwrap();
    assert_eq!(home.now(&all["Tide"]), (1, json!("2")));
    assert_eq!(home.say(json!({ "id": right }))["upto"], "1");
}

#[test]
fn a_tracker_number_inside_a_comic_needs_no_question_and_undo_removes_it_all() {
    let home = Home::new("tracker");
    let web = "<Number>4</Number><Web>https://anilist.co/manga/7/x</Web>";
    home.put_with("Odd Name/Chapter 4.cbz", 4, Some(web));
    home.put("Odd Name/Chapter 5.cbz", 5);
    let all = home.series();
    home.brings(json!([{ "title": "Tide", "kind": "comic", "upto": 4, "links": ["anilist:7"] }]));
    assert_eq!(home.now(&all["Odd Name"]), (1, json!("5")));
    assert_eq!(home.away(), 0);
    let jobs = home.ask("mihon", json!({ "list": true })).unwrap();
    let operation = &jobs["jobs"][0]["operation"];
    home.ask("mihon", json!({ "undo": operation })).unwrap();
    assert_eq!(home.now(&all["Odd Name"]), (0, Value::Null));
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0);
}

#[test]
fn a_series_on_a_server_goes_by_the_same_place() {
    let home = Home::new("server-place");
    let all = home.tide();
    let id = home.say(json!({ "title": "Tide", "upto": "3", "series": all["Tide"] }))["id"].clone();
    let there = |more: Value| {
        let mut told = json!({ "at": "abc.def", "title": "tide" });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        home.ask("whose", told).unwrap()
    };
    let asks = there(json!({}));
    assert_eq!((&asks["is"], &asks["maybe"]["id"]), (&Value::Null, &id));
    // Nothing moves until you say what it is.
    assert_eq!(there(json!({ "finished": "Chapter 4 · Team" }))["maybe"]["upto"], "3");
    assert_eq!(there(json!({ "id": id }))["is"]["reached"], 3000);
    let on = there(json!({ "finished": "Chapter 5 · Team · Title\nChapter 4 · Team\nChapter 300 · Team\nNotes" }));
    assert_eq!(on["is"]["upto"], "5");
    assert_eq!(home.now(&all["Tide"]).0, 5);
    let no = there(json!({ "not": id }));
    assert_eq!([&no["is"], &no["maybe"]], [&Value::Null; 2]);
}

#[test]
fn a_title_with_no_copy_is_on_the_shelf_by_how_far_you_are() {
    let home = Home::new("no-copy");
    let all = home.tide();
    home.brings(json!([
        { "title": "Tide", "kind": "comic", "state": "reading", "upto": 2 },
        { "title": "Lamp", "kind": "comic", "state": "reading", "upto": 43 },
        { "title": "Moth", "kind": "comic", "upto": 3 },
        { "title": "Wren", "kind": "comic", "state": "want" },
        { "title": "Salt", "kind": "book", "state": "finished" },
        { "title": "Fig", "kind": "comic", "state": "dropped", "upto": 1 },
        { "title": "Film", "kind": "film", "state": "reading" },
    ]));
    let ask = |more: Value| {
        let mut told = json!({ "away": true });
        told.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        home.ask("remembered", told).unwrap()
    };
    let names = |told: &Value| -> Vec<String> {
        told["remembered"].as_array().unwrap().iter().map(|one| one["title"].as_str().unwrap().into()).collect()
    };
    // Tide could be the one here, so it's asked about there and not shown twice.
    assert_eq!(names(&ask(json!({}))), ["Lamp", "Moth", "Wren", "Fig", "Salt"]);
    assert_eq!(names(&ask(json!({ "only": "reading" }))), ["Lamp", "Moth"]);
    assert_eq!(names(&ask(json!({ "only": "new" }))), ["Wren"]);
    assert_eq!(names(&ask(json!({ "only": "read" }))), ["Salt"]);
    let counts = ask(json!({ "only": "read" }))["counts"].clone();
    assert_eq!(counts, json!({ "new": 1, "reading": 2, "read": 1, "other": 1, "nocopy": 5 }));
    assert!(home.ask("remembered", json!({ "only": "read" })).is_err());
    // One you say it isn't has no copy, like the others.
    let tide = home.ask("whose", json!({ "series": all["Tide"] })).unwrap()["maybe"]["id"].clone();
    home.ask("whose", json!({ "series": all["Tide"], "not": tide })).unwrap();
    assert_eq!(names(&ask(json!({ "only": "reading" }))), ["Lamp", "Moth", "Tide"]);
    // Reading it on a server shows it by its name there, until you say that's something else.
    let online = json!({ "only": "reading", "online": "abc.def\tlamp" });
    assert_eq!(names(&ask(online.clone())), ["Moth", "Tide"]);
    let lamp = ask(json!({ "words": "lamp" }))["remembered"][0]["id"].clone();
    home.ask("whose", json!({ "at": "abc.def", "title": "lamp", "not": lamp })).unwrap();
    assert_eq!(names(&ask(online.clone())), ["Lamp", "Moth", "Tide"]);
    home.ask("whose", json!({ "at": "abc.def", "title": "lamp", "id": lamp })).unwrap();
    assert_eq!(names(&ask(online)), ["Moth", "Tide"]);
}
