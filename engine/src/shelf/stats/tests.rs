#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use crate::shelf::{
    Shelf,
    tests::{Temp, holds, stamp},
};
use serde_json::{Value, json};
use std::path::Path;

/// Two chapters of one series and one of another, signed.
fn library(temp: &Temp) -> (Shelf, Vec<String>) {
    let shelf = Shelf::open(&temp.0, Path::new("/comics")).unwrap();
    let change = shelf.begin().unwrap();
    for (n, name) in ["Low Tide/Chapter 1", "Low Tide/Chapter 2", "Orchard/Chapter 1"].into_iter().enumerate() {
        shelf.save(Path::new(&format!("/comics/{name}.cbz")), stamp(n as i64), &holds(&[n as u32, 9])).unwrap();
    }
    change.commit().unwrap();
    crate::sign::publish(&shelf, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    let releases = shelf.works(&[], 9).unwrap().iter().map(|w| w.release.unwrap().to_string()).collect();
    (shelf, releases)
}
fn ask(shelf: &Shelf, request: Value) -> Value {
    shelf.stats(&request.to_string()).unwrap()
}
fn add(shelf: &Shelf, release: &str, day: &str, hour: u8, seconds: u32, done: bool) -> Value {
    ask(shelf, json!({"op":"add","release":release,"day":day,"hour":hour,"seconds":seconds,"done":done}))
}

#[test]
fn nothing_is_counted_until_you_say_so_or_after_you_stop() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    let look = |day: &str| ask(&shelf, json!({"op":"look","day":day,"over":"all"}));
    assert_eq!(add(&shelf, &all[0], "2026-03-01", 9, 60, true), false);
    let empty = look("2026-03-01");
    assert_eq!((&empty["on"], &empty["since"], &empty["seconds"]), (&json!(false), &json!(null), &json!(0)));
    ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
    // Turning it on twice is turning it on once.
    ask(&shelf, json!({"op":"on","day":"2026-03-04"}));
    assert_eq!(add(&shelf, &all[0], "2026-03-01", 9, 60, false), false, "that's before it was on");
    assert_eq!(add(&shelf, &all[0], "2026-03-02", 9, 60, false), true);
    ask(&shelf, json!({"op":"off","day":"2026-03-05"}));
    assert_eq!(add(&shelf, &all[0], "2026-03-05", 9, 60, false), false);
    let after = look("2026-03-08");
    assert_eq!((&after["on"], &after["since"], &after["seconds"]), (&json!(false), &json!("2026-03-02"), &json!(60)));
    assert_eq!(after["missed"], 3, "the 6th, 7th and 8th");
}

#[test]
fn days_hours_series_and_finishes_add_up() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    ask(&shelf, json!({"op":"on","day":"2025-12-30"}));
    add(&shelf, &all[0], "2025-12-31", 23, 600, false);
    add(&shelf, &all[0], "2026-01-01", 0, 300, true);
    add(&shelf, &all[0], "2026-01-01", 0, 60, false);
    // Back on the last page an hour later. That's still one finish, and reading it again next day is another.
    add(&shelf, &all[0], "2026-01-01", 1, 5, true);
    add(&shelf, &all[0], "2026-01-02", 21, 100, true);
    add(&shelf, &all[1], "2026-01-02", 21, 0, true);
    add(&shelf, &all[2], "2026-01-02", 22, 3600, false);
    add(&shelf, "online.3.server.book", "2026-01-02", 22, 30, false);
    let year = ask(&shelf, json!({"op":"look","day":"2026-01-02","over":"year"}));
    assert_eq!((&year["seconds"], &year["days"], &year["finished"]), (&json!(4095), &json!(2), &json!(3)));
    assert_eq!((&year["hours"][0], &year["hours"][21], &year["hours"][23]), (&json!(360), &json!(100), &json!(0)));
    let names = |v: &Value| v["series"].as_array().unwrap().iter().map(|s| s["title"].clone()).collect::<Vec<_>>();
    assert_eq!(names(&year), ["Orchard", "Low Tide", "Read from your servers"]);
    let ever = ask(&shelf, json!({"op":"look","day":"2026-01-02","over":"all"}));
    assert_eq!((&ever["seconds"], &ever["missed"]), (&json!(4695), &json!(0)));

    // One series goes from every day, and the others stay.
    ask(&shelf, json!({"op":"forget","day":"2026-01-02","series":ever["series"][1]["id"]}));
    let left = ask(&shelf, json!({"op":"look","day":"2026-01-02","over":"all"}));
    assert_eq!(
        (names(&left), &left["seconds"]),
        (vec![json!("Orchard"), json!("Read from your servers")], &json!(3630))
    );
    // A book that's gone keeps its time, without its name.
    shelf.forget(Path::new("/comics/Orchard/Chapter 1.cbz")).unwrap();
    assert!(
        names(&ask(&shelf, json!({"op":"look","day":"2026-01-02","over":"all"})))
            .contains(&json!("No longer on your shelf"))
    );
}

#[test]
fn days_that_were_not_counted_are_said_and_never_filled_in() {
    let temp = Temp::new();
    let (shelf, _) = library(&temp);
    for (op, day) in
        [("on", "2026-03-02"), ("off", "2026-03-05"), ("on", "2026-03-10"), ("off", "2026-03-10"), ("on", "2026-03-10")]
    {
        ask(&shelf, json!({"op":op,"day":day}));
    }
    let missed = |over: &str, day: &str| ask(&shelf, json!({"op":"look","day":day,"over":over}))["missed"].clone();
    assert_eq!(missed("all", "2026-03-20"), 4, "the 6th to the 9th");
    // The days before the first one were never going to be counted. "Since" says so.
    assert_eq!((missed("month", "2026-03-20"), missed("year", "2026-03-20")), (json!(4), json!(4)));
    assert_eq!(missed("month", "2026-04-02"), 0);
    ask(&shelf, json!({"op":"off","day":"2026-04-02"}));
    ask(&shelf, json!({"op":"on","day":"2026-05-04"}));
    assert_eq!((missed("month", "2026-05-09"), missed("all", "2026-05-09")), (json!(3), json!(35)));
    assert!(shelf.stats(r#"{"op":"look","day":"2026-05-09","over":"week"}"#).is_err());
}

#[test]
fn a_request_is_checked() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
    let add = |day: &str, hour: i64, seconds: i64| {
        let told = json!({"op":"add","release":all[0],"day":day,"hour":hour,"seconds":seconds,"done":false});
        shelf.stats(&told.to_string())
    };
    for (day, hour, seconds) in [
        ("2026-02-30", 1, 1),
        ("2026-3-2", 1, 1),
        ("now", 1, 1),
        ("2026-03-02", 24, 1),
        ("2026-03-02", 1, 3601),
        ("2026-03-02", 1, -1),
        ("2026-03-02", 1, 0),
    ] {
        assert!(add(day, hour, seconds).is_err(), "{day} {hour} {seconds}");
    }
    assert!(shelf.stats(r#"{"op":"look","day":"2026-03-02","who":"me"}"#).is_err());
    assert!(shelf.stats(&" ".repeat(5000)).is_err());
    assert_eq!(ask(&shelf, json!({"op":"look","day":"2026-03-02","over":"all"}))["seconds"], 0);
}

#[test]
fn it_stays_on_this_device_and_goes_when_you_forget_what_you_read() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    let before = (shelf.facts().unwrap(), shelf.stands().unwrap());
    ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
    add(&shelf, &all[0], "2026-03-02", 9, 600, true);
    // What syncs, and what an agent's list depends on, hasn't heard of it.
    assert_eq!((shelf.facts().unwrap(), shelf.stands().unwrap()), before);
    assert!(crate::actions::find("stats").is_none());
    let trial = Temp::new();
    let copy = shelf.copy_to(&trial.0).unwrap();
    let told = ask(&copy, json!({"op":"look","day":"2026-03-02","over":"all"}));
    assert_eq!((&told["on"], &told["seconds"]), (&json!(false), &json!(0)));

    let file = temp.0.join("out.txt");
    ask(&shelf, json!({"op":"save","day":"2026-03-02","file":file}));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("10 min in all\nDays with reading: 1\n")
            && text.contains("Low Tide: 10 min")
            && text.contains("2026-03: 10 min"),
        "{text}"
    );

    shelf.read_to(&shelf.works(&[], 1).unwrap()[0], 1, false).unwrap();
    let (_, token) = shelf.forget_history(&temp.0, None).unwrap();
    assert_eq!(
        ask(&shelf, json!({"op":"look","day":"2026-03-02","over":"all"}))["seconds"],
        600,
        "a preview changes nothing"
    );
    shelf.forget_history(&temp.0, Some(&token.to_string())).unwrap();
    let left = ask(&shelf, json!({"op":"look","day":"2099-01-01","over":"all"}));
    assert_eq!((&left["on"], &left["seconds"], &left["count"]), (&json!(true), &json!(0), &json!(0)));
    assert_ne!(left["since"], "2026-03-02");
}
