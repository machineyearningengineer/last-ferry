#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;
use crate::{private::Private, shelf::Shelf};
use serde_json::Map;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc::channel,
    },
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Temp {
    fn new(name: &str) -> Temp {
        // A worker from an earlier open may still be finishing when the next case starts.
        let at = std::env::temp_dir().join(format!("ferry-looks-{name}-{}", getrandom::u64().unwrap()));
        fs::create_dir(&at).unwrap();
        fs::create_dir_all(at.join("shelf")).unwrap();
        Temp(at.canonicalize().unwrap())
    }
    fn picture(&self, name: &str, n: u8) {
        let at = self.0.join("shelf").join(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[n; 9]].concat()).unwrap();
    }
    fn shelf(&self) -> Shelf {
        Shelf::open(&self.0.join("home"), &self.0.join("shelf")).unwrap()
    }
    fn app(&self) -> Private {
        Private::new(self.0.join("shelf"), self.0.join("home"))
    }
}
fn said(app: &Private) -> Value {
    app.room().ask("looking", &Map::new()).unwrap()
}
/// Waits for the look to end, the way an app does.
fn over(app: &Private) -> Value {
    loop {
        let now = said(app);
        if now["on"] == false {
            return now;
        }
        thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn one_look_at_a_time_and_nobody_is_forgotten() {
    let looks = Arc::new(Looks::default());
    let (began, begins) = channel();
    let (go, wait) = channel::<R<bool>>();
    let inside = Arc::new(AtomicUsize::new(0));
    let look = {
        let inside = inside.clone();
        move || {
            assert_eq!(inside.fetch_add(1, SeqCst), 0, "two at once");
            began.send(()).unwrap();
            let said = wait.recv().unwrap();
            inside.fetch_sub(1, SeqCst);
            said
        }
    };
    looks.ask(look).unwrap();
    begins.recv().unwrap();
    // However many ask while it runs, there's one more after it.
    for _ in 0..3 {
        looks.ask(|| panic!("that would be a second one beside it")).unwrap();
    }
    go.send(Ok(true)).unwrap();
    begins.recv().unwrap();
    assert_eq!(looks.said(), json!({ "on": true, "asked": 4, "done": 1, "found": 1, "why": null }));
    go.send(Err("the drive isn't there".into())).unwrap();
    looks.wait();
    assert_eq!(looks.said(), json!({ "on": false, "asked": 4, "done": 2, "found": 1, "why": "the drive isn't there" }));
    // A crash is an answer too, and the next one starts afresh.
    looks.ask(|| panic!("on purpose")).unwrap();
    looks.wait();
    assert!(looks.said()["why"].as_str().unwrap().contains("crashed"));
    looks.ask(|| Ok(false)).unwrap();
    looks.wait();
    assert_eq!(looks.said(), json!({ "on": false, "asked": 6, "done": 4, "found": 1, "why": null }));
}

/// Nothing can be written while somebody holds the index, so the look can't end. Opening and asking don't wait for it.
#[test]
fn opening_and_asking_dont_wait_for_the_look() {
    let t = Temp::new("open");
    t.picture("One/1.png", 1);
    let mut app = t.app();
    let at = app.open("Phone").unwrap();
    assert_eq!(over(&app), json!({ "on": false, "asked": 1, "done": 1, "found": 1, "why": null }));
    let series = |app: &Private| app.room().ask("series", &Map::new()).unwrap()["series"].as_array().unwrap().len();
    assert_eq!(series(&app), 1);

    let (shelf, _) = (t.shelf(), t.picture("Two/1.png", 2));
    let change = shelf.begin().unwrap();
    assert_eq!(app.open("Phone").unwrap(), at);
    assert_eq!((series(&app), said(&app)["on"].clone()), (1, json!(true)));
    drop(change);
    assert_eq!(over(&app)["found"], 2);
    assert_eq!(series(&app), 2);

    // What was taken away goes too, and a look that finds nothing says so. By now both files are old enough to trust.
    fs::remove_dir_all(t.0.join("shelf/One")).unwrap();
    fs::File::open(t.0.join("shelf/Two/1.png")).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
    app.open("Phone").unwrap();
    assert_eq!((over(&app)["found"].clone(), series(&app)), (json!(3), 1));
    app.open("Phone").unwrap();
    assert_eq!(over(&app), json!({ "on": false, "asked": 4, "done": 4, "found": 3, "why": null }));
}

/// Stop at the same points on every run, even on a shelf small enough to read in one batch.
#[test]
fn sync_before_discovery_cannot_undo_another_devices_removal() {
    use crate::{gone, scan, sign};
    for (rebuild, duplicate) in [(true, false), (false, false), (false, true)] {
        let (a, b) = (Temp::new("sender"), Temp::new("receiver"));
        let (one, two) = (a.shelf(), b.shelf());
        a.picture("Zed/1.png", 9);
        scan::scan(&one, scan::Look::New, None).unwrap();
        sign::refresh(&one, &a.0.join("home")).unwrap();
        let same = one.works(&[], 1).unwrap()[0].same().unwrap();
        if !rebuild {
            b.picture("Other/1.png", 1);
            if duplicate {
                b.picture("Earlier/1.png", 9);
            }
            scan::scan(&two, scan::Look::New, None).unwrap();
            sign::refresh(&two, &b.0.join("home")).unwrap();
        }
        b.picture("Zed/1.png", 9);
        two.request_look().unwrap();
        // The sender removes it while the receiver's walk is queued. Sync on another connection.
        one.say_gone(&[(same, "Zed".into())]).unwrap();
        gone::settle(&one).unwrap();
        let sync = b.shelf();
        sync.hear(&one.facts().unwrap()).unwrap();
        gone::settle(&sync).unwrap();
        assert_eq!(sync.to_move().unwrap(), [same]);

        // A failed walk and a restart cannot turn an old index into evidence of absence.
        assert!(scan::scan_along(&two, &|_| Err("stopped".into())).is_err());
        drop((two, sync));
        let again = b.shelf();
        gone::settle(&again).unwrap();
        assert_eq!(again.to_move().unwrap(), [same]);
        scan::scan(&again, scan::Look::New, None).unwrap();
        assert!(!again.unsigned(1).unwrap().is_empty());
        gone::settle(&again).unwrap();
        assert_eq!(again.to_move().unwrap(), [same]);

        let mut app = b.app();
        app.open("Phone").unwrap();
        assert_eq!(over(&app)["why"], Value::Null);
        assert!(again.to_move().unwrap().is_empty());
        assert!(!b.0.join("shelf/Zed/1.png").exists());
        assert!(!b.0.join("shelf/Earlier/1.png").exists());
        one.hear(&again.facts().unwrap()).unwrap();
        gone::settle(&one).unwrap();
        assert!(one.removed(&same).unwrap());
        assert!(!a.0.join("shelf/Zed/1.png").exists());
    }
}

#[test]
fn a_remove_during_sync_reaches_the_next_open() {
    let (a, b, notes) = (Temp::new("removing"), Temp::new("syncing"), Temp::new("notes"));
    a.picture("Zed/1.png", 9);
    b.picture("Other/1.png", 1);
    let (mut one, mut two) = (a.app(), b.app());
    one.open("Phone").unwrap();
    assert_eq!(over(&one)["why"], Value::Null);
    let folder = json!({"folder": notes.0, "shelves": true});
    let sync = |room: &crate::private::Room| room.ask("sync", folder.as_object().unwrap()).unwrap();
    sync(&one.room());
    fs::create_dir_all(b.0.join("home")).unwrap();
    fs::copy(a.0.join("home/ours"), b.0.join("home/ours")).unwrap();
    two.open("Tablet").unwrap();
    assert_eq!(over(&two)["why"], Value::Null);
    b.picture("Zed/1.png", 9);
    b.shelf().request_look().unwrap();
    let id = &one.room().ask("series", &Map::new()).unwrap()["series"][0]["id"];
    let remove = json!({"id": id, "everywhere": true});
    let start = std::sync::Barrier::new(2);
    thread::scope(|s| {
        let room = one.room();
        let (start, remove) = (&start, &remove);
        s.spawn(move || {
            start.wait();
            room.ask("remove", remove.as_object().unwrap()).unwrap();
        });
        start.wait();
        sync(&two.room());
    });
    sync(&one.room());
    sync(&two.room());
    assert_eq!(b.shelf().to_move().unwrap().len(), 1);
    two.open("Tablet").unwrap();
    assert_eq!(over(&two)["why"], Value::Null);
    assert!(!b.0.join("shelf/Zed/1.png").exists());
    sync(&two.room());
    sync(&one.room());
    assert!(!a.0.join("shelf/Zed/1.png").exists());
}

/// The look at the folder you left stops, and leaves nothing half done.
#[test]
fn opening_another_folder_ends_the_look_at_this_one() {
    let (t, other) = (Temp::new("left"), Temp::new("next"));
    t.picture("One/1.png", 1);
    let shelf = t.shelf();
    shelf.set("called", "Phone").unwrap();
    let change = shelf.begin().unwrap();
    let mut app = t.app();
    app.open("Phone").unwrap();
    let room = app.room();
    app = other.app();
    app.open("Phone").unwrap();
    over(&app);
    drop(change);
    let how = loop {
        let how = room.ask("looking", &Map::new()).unwrap();
        if how["on"] == false {
            break how;
        }
        thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(how["why"], "Another folder is open now");
    assert!(shelf.total().unwrap().works == 0 && !shelf.looked().unwrap());
}

/// Hold each look until the action has its place. The next look must see the completed change.
#[test]
fn later_looks_cannot_pass_a_removal_or_a_change_of_privacy() {
    use std::time::{Duration, Instant};
    let limit = Duration::from_secs(10);
    for (name, ahead) in [("remove", 1), ("private", 2)] {
        let t = Temp::new(name);
        t.picture("One/1.png", 1);
        let mut app = t.app();
        app.open("Phone").unwrap();
        over(&app);
        let room = app.room();
        let series = room.ask("series", &Map::new()).unwrap()["series"][0]["id"].clone();
        let key = if name == "private" { "series" } else { "id" };
        let mut args = Map::from_iter([(key.into(), series)]);
        if name == "remove" {
            args.insert("everywhere".into(), json!(true));
        }
        let (began, begins) = channel();
        let (go, wait) = channel();
        let root = t.0.clone();
        room.looks()
            .ask(move || {
                let changed = if name == "private" {
                    !Shelf::open(&root.join("home"), &root.join("shelf"))?.private()?.is_empty()
                } else {
                    !root.join("shelf/One/1.png").exists()
                };
                began.send(changed).unwrap();
                wait.recv_timeout(limit).unwrap();
                Ok(false)
            })
            .unwrap();
        assert!(!begins.recv_timeout(limit).unwrap());
        if ahead == 2 {
            app.open("Phone").unwrap();
        }
        let other = room.clone();
        let action = thread::spawn(move || other.ask(name, &args));
        let start = Instant::now();
        while room.looks().how().actions[ahead] == 0 {
            assert!(start.elapsed() < limit && !action.is_finished());
            thread::yield_now();
        }
        if ahead == 2 {
            go.send(()).unwrap();
            assert!(!begins.recv_timeout(limit).unwrap());
        }
        for _ in 0..10 {
            app.open("Phone").unwrap();
        }
        go.send(()).unwrap();
        assert!(begins.recv_timeout(limit).unwrap(), "{name} was overtaken");
        go.send(()).unwrap();
        action.join().unwrap().unwrap();
        assert_eq!(over(&app)["done"], ahead + 2);
    }
}

#[test]
fn opening_during_an_action_queues_the_look_without_blocking() {
    let looks = Arc::new(Looks::default());
    let first = looks.turn();
    let second = looks.turn();
    let (began, begins) = channel();
    let other = looks.clone();
    looks
        .ask(move || {
            began.send(other.how().actions[0]).unwrap();
            Ok(false)
        })
        .unwrap();
    assert!(looks.on());
    drop(first);
    assert_eq!(looks.how().actions[0], 1);
    drop(second);
    assert_eq!(begins.recv_timeout(std::time::Duration::from_secs(10)).unwrap(), 0);
    looks.wait();
    assert!(!looks.on());
}
