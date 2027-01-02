//! Two computers with one key, publishing to one folder.
use super::{Desk, stop};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    fs,
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

/// Another computer with the same key and a comic of its own.
fn pair(name: &str) -> (Desk, Desk) {
    let (one, two) = (Desk::new(name).named(), Desk::new(&format!("{name}-b")));
    fs::create_dir_all(two.0.0.join("home")).unwrap();
    fs::copy(one.0.0.join("home/key"), two.0.0.join("home/key")).unwrap();
    let two = two.named();
    assert_eq!(one.notice().file_name(), two.notice().file_name());
    one.0.put("Low Tide/1.cbz", 1);
    two.0.put("Paper Fox/1.cbz", 2);
    (one, two)
}
/// What's really there, as somebody who reads the folder finds it.
fn there(desk: &Desk, at: &Path) -> Vec<&'static str> {
    let notice = fs::read_to_string(at.join("by").join(desk.notice().file_name().unwrap())).unwrap();
    let all = fs::read_dir(at.join("f")).unwrap().map(|e| e.unwrap());
    let all = all.filter(|e| notice.contains(e.file_name().to_str().unwrap()));
    let list = all.map(|e| fs::read_to_string(e.path()).unwrap()).collect::<String>();
    ["Low Tide", "Paper Fox"].into_iter().filter(|title| list.contains(title)).collect()
}

#[test]
fn two_at_once_take_turns() {
    stop::everywhere(7, |n| {
        let (one, two) = pair(&format!("together-{n}"));
        let to = one.out();
        let asked = |desk: &Desk, title: &str| {
            let mut told = json!({ "series": desk.0.series()[title], "to": to });
            told["check"] = desk.0.ask("publish", told.clone()).unwrap()["check"].clone();
            told
        };
        let (first, second) = (asked(&one, "Low Tide"), asked(&two, "Paper Fox"));
        let run = |desk: &Desk, told: Value| desk.0.ask("publish", told).map_err(|e| e.to_string());
        let (a, b) = thread::scope(|all| {
            let (a, b) = (all.spawn(|| run(&one, first)), all.spawn(|| run(&two, second)));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!((&a.unwrap()["alone"], &b.unwrap()["alone"]), (&Value::Null, &Value::Null));
        assert_eq!(there(&one, &to), ["Low Tide", "Paper Fox"]);
    });
}

#[test]
fn a_folder_that_cant_be_locked_says_so_and_never_says_published_when_it_isnt() {
    let whole = pair("together-all").0;
    let all = stop::count(|| whole.publish("Low Tide").unwrap());
    let (fine, stopped) = (AtomicUsize::new(0), AtomicUsize::new(0));
    // The other one publishes all of its own at each place the first could be.
    stop::everywhere(all - 1, |n| {
        let (one, two) = pair(&format!("together-other-{n}"));
        let (to, two, went) = (one.out(), Rc::new(two), Rc::new(RefCell::new(None)));
        let (from, tell) = (Rc::clone(&two), Rc::clone(&went));
        let other = move || *tell.borrow_mut() = Some(from.publish_as("Paper Fox", json!({ "to": to })).unwrap());
        let done = stop::without_a_lock(|| stop::meanwhile(n, other, || one.publish("Low Tide")));
        match done {
            Ok(done) => {
                fine.fetch_add(1, Ordering::Relaxed);
                assert!(done["alone"].as_str().unwrap().contains("can’t lock that folder"));
                assert!(there(&one, Path::new(done["to"].as_str().unwrap())).contains(&"Low Tide"), "at {n}");
            }
            Err(why) => {
                stopped.fetch_add(1, Ordering::Relaxed);
                assert!(why.contains("Another device published to this folder"), "{why}");
            }
        }
        // The other one said it's published, so it still is, wherever it went.
        let went = went.take().unwrap();
        assert!(there(&two, Path::new(went["to"].as_str().unwrap())).contains(&"Paper Fox"), "at {n}");
    });
    let (fine, stopped) = (fine.into_inner(), stopped.into_inner());
    assert!(fine > 0 && stopped > 2, "{fine} and {stopped}");
}
