#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
//! What a clock, another program and a server can do to the counting.
use super::tests::{add, ask, kept, library};
use crate::shelf::{
    Shelf,
    db::performance::reads,
    tests::{Temp, holds, stamp},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{path::Path, time::Instant};

fn look(shelf: &Shelf, day: &str) -> Value {
    ask(shelf, json!({"op":"look","day":day,"over":"all"}))
}
/// Another program with the same file open.
fn other(home: &Path) -> Connection {
    Connection::open(home.join("yours.db")).unwrap()
}

#[test]
fn each_chapter_from_a_server_is_finished_once() {
    let temp = Temp::new();
    let (shelf, _) = library(&temp);
    ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
    for book in ["aa", "bb", "cc"] {
        add(&shelf, &format!("online.{book}.s1.list"), "2026-03-02", 9, 60, true);
    }
    // Back to its last page, in another hour, from another list and past midnight.
    for (day, hour) in [("2026-03-02", 9), ("2026-03-02", 10), ("2026-03-03", 0)] {
        add(&shelf, "online.aa.s1.search", day, hour, 60, true);
    }
    let told = look(&shelf, "2026-03-03");
    assert_eq!((&told["finished"], &told["seconds"], &told["count"]), (&json!(3), &json!(360), &json!(1)));
    let servers = &told["series"][0];
    assert_eq!((&servers["title"], &servers["finished"]), (&json!("Read from your servers"), &json!(3)));
    ask(&shelf, json!({"op":"forget","day":"2026-03-03","series":servers["id"]}));
    assert_eq!(look(&shelf, "2026-03-03")["count"], 0);
}

#[test]
fn forgetting_says_when_its_still_in_the_files_and_tries_again() {
    for reopen in [false, true] {
        let temp = Temp::new();
        let (mut shelf, all) = library(&temp);
        ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
        add(&shelf, &all[0], "2026-03-07", 9, 60, false);
        // It stays open to the end, because the last to close a file tidies it.
        let reader = other(&temp.0);
        reader.execute_batch("begin").unwrap();
        reader.query_row("select count(*) from spent", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(ask(&shelf, json!({"op":"forget","day":"2026-03-08"})), false);
        assert_eq!(look(&shelf, "2026-03-08")["owed"], true);
        assert!(kept(&temp.0, "2026-03-07"));
        reader.execute_batch("rollback").unwrap();
        if reopen {
            shelf = Shelf::open(&temp.0, Path::new("/comics")).unwrap();
        } else {
            add(&shelf, &all[0], "2026-03-08", 9, 60, false);
        }
        assert!(!kept(&temp.0, "2026-03-07"), "reopened: {reopen}");
        assert_eq!(look(&shelf, "2026-03-08")["owed"], false);
        assert_eq!(ask(&shelf, json!({"op":"forget","day":"2026-03-08"})), true);
    }
}

#[test]
fn quitting_waits_for_nobody_when_nothing_is_counted() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    let writer = other(&temp.0);
    let quit = || {
        let told =
            json!({"op":"add","release":all[0],"day":"2026-03-02","hour":9,"seconds":60,"done":true,"leaving":true});
        shelf.stats(&told.to_string())
    };
    writer.execute_batch("begin immediate").unwrap();
    assert_eq!(quit().unwrap(), false);
    writer.execute_batch("rollback").unwrap();
    ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
    writer.execute_batch("begin immediate").unwrap();
    let began = Instant::now();
    assert!(quit().is_err(), "somebody else is writing");
    assert!(began.elapsed().as_secs() < 4, "it waited {:?}", began.elapsed());
    writer.execute_batch("rollback").unwrap();
    assert_eq!(quit().unwrap(), true);
}

#[test]
fn starting_with_the_clock_ahead_still_counts_once_its_put_right() {
    for stop in [false, true] {
        let temp = Temp::new();
        let (shelf, all) = library(&temp);
        let today = shelf.db.one("select date('now', 'localtime')", [], |r| r.get::<_, String>(0)).unwrap().unwrap();
        ask(&shelf, json!({"op":"on","day":"2099-01-01"}));
        if stop {
            ask(&shelf, json!({"op":"off","day":"2099-01-02"}));
            ask(&shelf, json!({"op":"on","day":today}));
        }
        assert_eq!(add(&shelf, &all[0], &today, 9, 60, false), true);
        let told = look(&shelf, &today);
        assert_eq!((&told["since"], &told["seconds"], &told["missed"]), (&json!(today), &json!(60), &json!(0)));
    }
}

#[test]
fn a_wrong_clock_leaves_finished_stretches_alone() {
    let temp = Temp::new();
    let (shelf, all) = library(&temp);
    let today = shelf.db.one("select date('now', 'localtime')", [], |r| r.get::<_, String>(0)).unwrap().unwrap();
    // To a clock that's behind, real days look like they haven't come.
    ask(&shelf, json!({"op":"on","day":"2098-01-01"}));
    shelf.db.run("update yours.counting set ended = '2098-02-01'", []).unwrap();
    ask(&shelf, json!({"op":"on","day":"2098-03-01"}));
    let rows = || {
        let read = |r: &rusqlite::Row| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?));
        shelf
            .db
            .all("select began, ended from yours.counting where shelf = ? order by spot", [shelf.folder()], read)
            .unwrap()
    };
    let before = [("2098-01-01".into(), Some("2098-02-01".into())), ("2098-03-01".into(), None)];
    assert_eq!(rows(), before, "starting again leaves the finished one");
    assert_eq!(look(&shelf, &today)["since"], json!(today));
    assert_eq!(rows(), before, "looking changes nothing");
    assert_eq!(add(&shelf, &all[0], &today, 9, 60, false), true);
    assert_eq!(rows(), [before[0].clone(), (today, None)]);
}

#[test]
fn forgetting_a_long_series_doesnt_look_at_every_row_for_each_chapter() {
    let steps = |chapters: u32| {
        let temp = Temp::new();
        let shelf = Shelf::open(&temp.0, Path::new("/comics")).unwrap();
        let change = shelf.begin().unwrap();
        for n in 0..chapters {
            let path = format!("/comics/Low Tide/Chapter {n}.cbz");
            shelf.save(Path::new(&path), stamp(n.into()), &holds(&[n, 9999])).unwrap();
        }
        change.commit().unwrap();
        crate::sign::publish(&shelf, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
        ask(&shelf, json!({"op":"on","day":"2026-03-02"}));
        for work in shelf.works(&[], 9999).unwrap() {
            add(&shelf, &work.release.unwrap().to_string(), "2026-03-02", 9, 60, false);
        }
        let id = look(&shelf, "2026-03-02")["series"][0]["id"].clone();
        let began = Instant::now();
        let (_, [_, steps, ..]) = reads(|| shelf.forget_part(id.as_str().unwrap())).unwrap();
        eprintln!("{chapters} chapters: {steps} steps, {:?}", began.elapsed());
        assert_eq!(look(&shelf, "2026-03-02")["count"], 0);
        steps
    };
    let (few, many) = (steps(25), steps(200));
    assert!(many < few * 12, "8 times the chapters took {many} steps, and not {few}");
}
