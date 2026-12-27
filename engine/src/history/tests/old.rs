//! A list is old news. It never beats what you did, here or on a device that isn't here to ask.
use super::*;

/// What two devices know, once each has heard the other.
fn swap(one: &Home, two: &Home) {
    let (a, b) = (one.shelf(), two.shelf());
    a.hear(&b.facts().unwrap()).unwrap();
    b.hear(&a.facts().unwrap()).unwrap();
    assert_eq!(a.facts().unwrap(), b.facts().unwrap());
}
fn manga(title: &str, link: u64, upto: &str, status: &str) -> String {
    xml(upto, status).replace(">13<", &format!(">{link}<")).replace("Mars Mail & Co", title)
}

#[test]
fn what_you_did_on_another_device_counts() {
    let (phone, desk) = (Home::new("phone"), Home::new("desk"));
    phone.import(xml("12", "Reading").as_bytes());
    let id = phone.one("mars")["id"].clone();
    phone.ask("remember", json!({ "id": id, "upto": "50" })).unwrap();
    // The other one hasn't heard, and it's given the same old list.
    desk.import(xml("12", "Reading").as_bytes());
    swap(&phone, &desk);
    assert_eq!([phone.one("mars")["upto"].clone(), desk.one("mars")["upto"].clone()], ["50", "50"]);
    phone.ask("remember", json!({ "id": id, "off": true })).unwrap();
    let late = Home::new("late");
    late.import(xml("12", "Reading").as_bytes());
    swap(&phone, &late);
    assert_eq!(late.ask("remembered", json!({})).unwrap()["all"], 0, "it came back");
}
#[test]
fn between_two_lists_the_furthest_one_counts() {
    let (one, two) = (Home::new("near"), Home::new("far"));
    one.import(xml("9", "Reading").as_bytes());
    two.import(xml("100", "Completed").as_bytes());
    swap(&one, &two);
    let now = one.one("mars");
    assert_eq!([&now["upto"], &now["state"]], ["100", "finished"]);
}
#[test]
fn the_furthest_list_says_how_it_goes_whichever_device_it_was_on() {
    for (near, far) in [(["20", "On-Hold"], ["80", "Reading"]), (["40", "Completed"], ["60", "Reading"])] {
        let (one, two, both) = (Home::new("s1"), Home::new("s2"), Home::new("s3"));
        for (home, lists) in [(&one, vec![near]), (&two, vec![far]), (&both, vec![near, far])] {
            for [upto, status] in lists {
                home.import(xml(upto, status).as_bytes());
            }
        }
        swap(&one, &two);
        for home in [&one, &two, &both] {
            assert_eq!([&home.one("mars")["upto"], &home.one("mars")["state"]], [far[0], "reading"]);
        }
    }
}
#[test]
fn removed_on_one_it_stays_so_when_another_only_has_a_list() {
    let (phone, desk) = (Home::new("gone-1"), Home::new("gone-2"));
    // The phone knows it by two links, and the desk is only given the second.
    let track = b(18, [n(1, 2), n(100, 30013), n(9, 1)].concat());
    let both = [track, b(18, [n(1, 1), n(100, 13), n(9, 1)].concat())].concat();
    phone.import(&b(1, [n(1, 7), b(2, "/m"), b(3, "Mars Mail & Co"), both].concat()));
    let id = phone.one("mars")["id"].clone();
    phone.ask("remember", json!({ "id": id, "off": true })).unwrap();
    desk.import(xml("12", "Reading").as_bytes());
    swap(&phone, &desk);
    for home in [&phone, &desk] {
        assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0, "it came back");
        assert_eq!(home.ask("remembered", json!({ "off": true })).unwrap()["all"], 1);
    }
    // You can still want it back, and then it's all one thing.
    desk.ask("remember", json!({ "id": id, "back": true })).unwrap();
    assert_eq!(desk.one("mars")["upto"], "12");
}
#[test]
fn what_you_said_yourself_stays_until_a_list_is_further() {
    let home = Home::new("myself");
    home.import(xml("40", "Completed").as_bytes());
    let id = home.one("mars")["id"].clone();
    home.ask("remember", json!({ "id": id, "state": "reading" })).unwrap();
    assert_eq!(home.import(xml("40", "Completed").as_bytes()), [0, 0, 1, 0]);
    // "Completed" without a chapter says nothing about eighty of them.
    home.ask("remember", json!({ "id": id, "upto": "80", "began": "" })).unwrap();
    assert_eq!(home.import(xml("0", "Completed").as_bytes()), [0, 0, 1, 0]);
    assert_eq!((&home.one("mars")["state"], &home.one("mars")["began"]), (&json!("reading"), &Value::Null));
    home.ask("remember", json!({ "id": id, "upto": "", "state": "" })).unwrap();
    assert_eq!(home.import(xml("90", "Completed").as_bytes()), [0, 0, 1, 0]);
}
#[test]
fn a_link_or_a_day_is_worth_bringing_in() {
    let home = Home::new("filled");
    home.ask("remember", json!({ "title": "Mars Mail & Co", "upto": "50", "state": "reading" })).unwrap();
    let said = home.resolve(xml("12", "Reading").as_bytes(), home.one("mars")["id"].as_str().unwrap());
    assert_eq!((counts(&said), &said["filled"]), ([0, 0, 0, 0], &json!(1)));
    assert_eq!(home.one("mars")["began"], "2019-05");
    assert_eq!(home.import(xml("12", "Reading").as_bytes()), [0, 0, 1, 0]);
}
#[test]
fn a_list_comes_in_by_name() {
    let home = Home::new("order");
    for (title, link, upto) in [("Beta", 1, "9"), ("Alpha", 2, "3"), ("Gamma", 3, "700")] {
        home.import(manga(title, link, upto, "Reading").as_bytes());
    }
    let page = |after: &Value| home.ask("remembered", json!({ "most": 1, "after": after })).unwrap();
    let mut at = json!("");
    for name in ["Alpha", "Beta", "Gamma"] {
        let now = page(&at);
        assert_eq!(now["remembered"][0]["title"], name);
        at = now["next"].clone();
    }
}
#[test]
fn a_pause_from_before_you_carried_on_is_over() {
    let home = Home::new("paused");
    home.ask(
        "remember",
        json!({ "title": "Mars Mail & Co", "link": "mal/manga:13", "state": "reading", "upto": "20" }),
    )
    .unwrap();
    for (upto, status, says) in
        [("19", "On-Hold", 0), ("20", "On-Hold", 0), ("0", "Plan to Read", 0), ("21", "On-Hold", 1)]
    {
        assert_eq!(home.import(xml(upto, status).as_bytes())[1], says, "{upto} {status}");
    }
    assert_eq!(home.one("mars")["state"], "paused");
}
#[test]
fn a_removed_link_stays_removed_even_with_another_live_title() {
    let home = Home::new("mars");
    home.ask("remember", json!({ "title": "Mars", "link": "mal/manga:1" })).unwrap();
    home.ask("remember", json!({ "link": "mal/manga:1", "off": true })).unwrap();
    home.ask("remember", json!({ "title": "Mars", "link": "anilist:2", "upto": "3" })).unwrap();
    // The other one with that name isn't what this is about.
    assert_eq!(home.import(manga("Mars", 1, "99", "Reading").as_bytes()), [0, 0, 0, 1]);
    assert_eq!(
        (home.one("mars")["upto"].clone(), home.one("mars")["links"].clone()),
        (json!("3"), json!(["anilist:2"]))
    );
    // A name written another way isn't the same name.
    home.ask("remember", json!({ "title": "K-ON!", "upto": "1" })).unwrap();
    assert_eq!(home.import(manga("K-ON!!", 77, "2", "Reading").as_bytes()), [1, 0, 0, 0]);
}
#[test]
fn a_link_you_took_back_stays_away() {
    let home = Home::new("unlinked");
    home.import(xml("5", "Reading").as_bytes());
    let id = home.one("mars")["id"].clone();
    home.ask("remember", json!({ "id": id, "link": "mal/manga:" })).unwrap();
    // You said it isn't that one, so that's another.
    assert_eq!(home.import(xml("9", "Reading").as_bytes()), [1, 0, 0, 0]);
    assert_eq!(home.import(xml("9", "Reading").as_bytes()), [0, 0, 1, 0]);
    let all = home.ask("remembered", json!({})).unwrap();
    let mine = all["remembered"].as_array().unwrap().iter().find(|one| one["id"] == id).unwrap();
    assert_eq!((&mine["links"], &mine["upto"]), (&json!([]), &json!("5")));
}
#[test]
fn a_folder_on_a_phone_is_the_same_one_every_time() {
    let local = |url: &str| b(1, [n(1, 0), b(2, url), b(3, "One Piece"), chapter(5.0, true)].concat());
    for (name, url) in [("space", "One Piece".to_string()), ("long", "x".repeat(300))] {
        let (one, two) = (Home::new(name), Home::new(&format!("{name}-2")));
        one.import(&local(&url));
        two.import(&local(&url));
        swap(&one, &two);
        assert_eq!((one.one("one piece")["upto"].clone(), one.import(&local(&url))), (json!("5"), [0, 0, 1, 0]));
        one.ask("remember", json!({ "id": one.one("one piece")["id"], "off": true })).unwrap();
        assert_eq!(one.import(&local(&url)), [0, 0, 0, 1]);
    }
}
#[test]
fn an_odd_number_or_day_costs_only_itself() {
    let dated = [n(1, 7), b(2, "/m"), b(3, "Daily"), chapter(41.0, true), chapter(20_240_115.0, true)].concat();
    let home = Home::new("odd");
    home.import(&b(1, dated));
    assert_eq!(home.one("daily")["upto"], "41");
    home.import(xml("50", "Reading").replace("2019-05-00", "2019-02-30").as_bytes());
    let mars = home.one("mars");
    assert_eq!((&mars["upto"], &mars["began"]), (&json!("50"), &Value::Null));
    // Midnight in Berlin is still the day before in London.
    let track = b(18, [n(1, 1), n(3, 5), n(9, 1), n(10, 1_714_687_200_000)].concat());
    home.import(&b(1, [n(1, 7), b(2, "/b"), b(3, "Berlin"), track].concat()));
    assert_eq!(home.one("berlin")["began"], "2024-05-03");
}
#[test]
fn a_backup_that_starts_like_words_is_still_a_backup() {
    let one = [n(1, 7), b(2, "/m/x"), b(3, "A")].concat();
    let long = b(1, [one.clone(), b(5, "x".repeat(60 - one.len() - 2))].concat());
    assert_eq!(long[1], b'<');
    assert_eq!(Home::new("words").import(&long), [1, 0, 0, 0]);
}

#[test]
fn advancing_with_the_same_state_keeps_it_with_the_furthest_chapter() {
    let (a, b) = (Home::new("reading-again"), Home::new("paused-earlier"));
    a.import(xml("10", "Reading").as_bytes());
    a.import(xml("30", "Reading").as_bytes());
    b.import(xml("20", "On-Hold").as_bytes());
    swap(&a, &b);
    let now = b.one("mars");
    assert_eq!([&now["upto"], &now["state"]], ["30", "reading"]);
    assert_eq!(b.import(xml("30", "Reading").as_bytes()), [0, 0, 1, 0]);
}

#[test]
fn advancing_by_one_thousandth_moves_both_clocks() {
    let (a, b) = (Home::new("fraction-first"), Home::new("fraction-next"));
    for (home, upto, state) in [(&a, "1", "finished"), (&b, "1.001", "reading")] {
        let list = json!({"ferry":"list", "version":1, "things":[
            {"title":"Mars", "kind":"comic", "links":["mal/manga:13"], "upto":upto, "state":state}
        ]});
        home.import(list.to_string().as_bytes());
    }
    swap(&a, &b);
    let now = a.one("mars");
    assert_eq!([&now["upto"], &now["state"]], ["1.001", "reading"]);
}

#[test]
fn advancing_with_the_same_state_does_not_rewrite_a_personal_choice() {
    let home = Home::new("personal-clock");
    home.ask("remember", json!({"title":"Mars", "link":"mal/manga:13", "state":"reading", "upto":"10"})).unwrap();
    let state = || home.shelf().facts().unwrap().into_iter().find(|f| f.what == "state").unwrap();
    let before = state();
    home.import(xml("30", "Reading").as_bytes());
    assert_eq!(home.one("mars")["upto"], "30");
    assert_eq!(state(), before);
}
