//! An app keeps a series while its owner does other things, from a server that isn't always there.
use crate::private::{Private, Room};
use desk::{Says, Server, comic, slowly};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, thread::sleep, time::Duration};

mod desk;

struct App {
    dir: PathBuf,
    app: Private,
}
impl App {
    fn new(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("ferry-keeping-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        App::open(dir)
    }
    fn open(dir: PathBuf) -> App {
        let mut app = Private::new(dir.join("comics"), dir.join("data"));
        app.open("Mira's phone").unwrap();
        App { dir, app }
    }
    fn room(&self) -> Room {
        self.app.room()
    }
    fn ask(&self, name: &str, told: Value) -> Value {
        self.room().ask(name, told.as_object().unwrap()).unwrap()
    }
    /// Connects the server, and asks for the whole series.
    fn keep(&self, server: &Server) {
        self.connect(server);
        self.keep_series();
    }
    fn connect(&self, server: &Server) {
        self.ask("connect", json!({ "address": format!("{}/opds", server.at), "name": "Attic" }));
    }
    fn keep_series(&self) {
        let top = self.ask("browse", json!({ "at": "Attic" }));
        self.ask("keep", json!({ "at": top["folders"][0]["at"] }));
    }
    fn row(&self) -> Value {
        self.ask("coming", json!({}))["coming"][0].clone()
    }
    /// Waits until this is so.
    fn until(&self, what: &str, so: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..500 {
            let row = self.row();
            if so(&row) {
                return row;
            }
            sleep(Duration::from_millis(20));
        }
        panic!("{what}: {}", self.row());
    }
    fn files(&self) -> Vec<String> {
        let dir = fs::read_dir(self.dir.join("comics/Harbour Lights")).into_iter().flatten().flatten();
        let mut all: Vec<_> = dir.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    }
    fn half(&self) -> bool {
        fs::read_dir(self.dir.join("comics"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".part"))
    }
}
impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn what_cannot_be_kept_is_named_and_the_rest_arrives() {
    let (app, server) = (App::new("odd"), Server::new());
    server.has(&[("One", comic(1)), ("Two", Says::File(b"Rar!\x1a\x07\x01\0 and more".to_vec())), ("Three", comic(3))]);
    app.keep(&server);
    let row = app.until("it ends", |row| row["over"] == true);
    assert_eq!((&row["refused"][0]["title"], &row["have"], &row["comics"]), (&json!("Two"), &json!(2), &json!(3)));
    assert_eq!(app.files(), ["One.cbz", "Three.cbz"]);
    // It says so until you've seen it, and nothing more is asked of the server.
    let asked = server.asked();
    assert_eq!(app.ask("resume", json!({}))["left"], 0);
    assert_eq!((app.row()["over"].clone(), server.asked()), (json!(true), asked));
    assert_eq!(app.ask("forget", json!({ "id": row["id"] }))["forgotten"], 1);
    assert!(app.row().is_null());
    assert_eq!(app.ask("shown", json!({}))["private"][0]["title"], "Harbour Lights");
}
#[test]
fn a_kept_comic_says_where_you_are_in_it_when_you_look_at_its_server() {
    let (app, server) = (App::new("where"), Server::new());
    server.has(&[("One", comic(1)), ("Two", Says::Broken)]);
    app.keep(&server);
    app.until("the first one comes", |row| row["have"] == 1);
    let at = app.ask("browse", json!({ "at": "Attic" }))["folders"][0]["at"].clone();
    let books = || app.ask("browse", json!({ "at": at }))["books"].clone();
    let all = books();
    assert_eq!(all[0]["local_at"], json!({ "page": null, "pages": 1, "done": false }));
    assert!(all[1]["local_at"].is_null() && all[1]["local_release"].is_null(), "{all}");
    app.ask("read", json!({ "release": all[0]["local_release"] }));
    assert_eq!(books()[0]["local_at"]["done"], true);
}
#[test]
fn one_broken_comic_does_not_hold_up_the_rest() {
    let (app, server) = (App::new("broken"), Server::new());
    server.has(&[("One", Says::Broken), ("Two", comic(2)), ("Three", comic(3))]);
    app.keep(&server);
    let row = app.until("it says what's wrong", |row| row["stuck"].is_string());
    assert!(row["stuck"].as_str().unwrap().starts_with("One: "), "{row}");
    assert_eq!((app.files(), &row["over"]), (vec!["Three.cbz".into(), "Two.cbz".into()], &json!(false)));
    server.says("One", comic(1));
    app.ask("resume", json!({}));
    app.until("the last one comes", Value::is_null);
    assert_eq!(app.files().len(), 3);
}
#[test]
fn a_server_that_shuts_you_out_is_left_alone_until_you_connect_it_again() {
    let (app, server) = (App::new("shut"), Server::new());
    server.has(&[("One", comic(1)), ("Two", slowly(2)), ("Three", comic(3))]);
    app.keep(&server);
    app.until("one is here", |row| row["have"] == 1);
    server.shut(true);
    server.says("Two", comic(2));
    app.until("it says so", |row| row["stuck"].as_str().is_some_and(|why| why.contains("doesn't let Ferry in")));
    let asked = server.asked();
    sleep(Duration::from_secs(6)); // longer than the first wait for a server that's only away
    assert_eq!(server.asked(), asked, "it tried the door again");
    server.shut(false);
    app.ask("connect", json!({ "address": format!("{}/opds", server.at), "name": "Attic" }));
    app.until("the rest comes", Value::is_null);
    assert_eq!(app.files().len(), 3);
}
#[test]
fn a_pause_stops_halfway_through_a_comic_and_outlives_the_index() {
    let (app, server) = (App::new("pause"), Server::new());
    server.has(&[("One", comic(1)), ("Two", slowly(2)), ("Three", comic(3))]);
    app.keep(&server);
    app.until("one is here", |row| row["have"] == 1 && row["label"] == "Two" && app.half());
    let row = app.row();
    assert_eq!((&row["place"], &row["here"]), (&json!("486172626f7572204c69676874732f"), &json!(1)), "{row}");
    assert_eq!(app.ask("hold", json!({ "id": row["place"] }))["paused"], 1);
    assert!((0..200).any(|_| !app.half() || (sleep(Duration::from_millis(20)), false).1), "it went on");
    // The index goes, and the app starts again.
    let dir = std::mem::take(&mut { app }.dir);
    for file in fs::read_dir(dir.join("data")).unwrap().flatten().map(|e| e.path()) {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if name.contains(".db") && !name.starts_with("yours") {
            fs::remove_file(file).unwrap();
        }
    }
    server.says("Two", comic(2));
    let app = App::open(dir);
    sleep(Duration::from_millis(300));
    assert_eq!((app.row()["paused"].clone(), app.files().len()), (json!(true), 1));
    assert_eq!(app.ask("resume", json!({}))["left"], 1);
    app.until("the rest comes", Value::is_null);
    assert_eq!(app.files().len(), 3);
}
#[test]
fn nothing_more_comes_from_a_server_you_drop_or_a_series_you_remove() {
    for drop in [true, false] {
        let (app, server) = (App::new(if drop { "drop" } else { "remove" }), Server::new());
        server.has(&[("One", comic(1)), ("Two", slowly(2)), ("Three", comic(3))]);
        app.keep(&server);
        app.until("one is here", |row| row["have"] == 1 && row["place"].is_string() && app.half());
        if drop {
            app.ask("disconnect", json!({ "server": "Attic" }));
        } else {
            app.ask("remove", json!({ "id": app.row()["place"], "everywhere": true }));
        }
        assert!(app.row().is_null());
        server.says("Two", comic(2));
        assert!((0..200).any(|_| !app.half() || (sleep(Duration::from_millis(20)), false).1), "it went on");
        sleep(Duration::from_millis(300));
        assert_eq!(app.files().len(), usize::from(drop));
    }
}
/// The place of a series on the shelf, by its name.
fn place(app: &App) -> Value {
    app.ask("shown", json!({}))["private"][0]["id"].clone()
}
#[test]
fn removing_a_series_ends_a_second_ask_for_it_that_has_not_started() {
    let (app, server) = (App::new("again"), Server::new());
    server.has(&[("One", comic(1))]);
    app.keep(&server);
    app.until("it's all here", Value::is_null);
    app.until("it's on the shelf", |_| place(&app).is_string());
    // More came out. It's asked for again, and it's stuck before anything says where it goes.
    server.has(&[("One", comic(1)), ("Two", comic(2))]);
    let at = app.ask("browse", json!({ "at": "Attic" }))["folders"][0]["at"].clone();
    server.shut(true);
    app.ask("keep", json!({ "at": at }));
    let row = app.until("it's shut out", |row| row["stuck"].is_string());
    assert!(row["place"].is_null(), "{row}");
    app.ask("remove", json!({ "id": place(&app), "everywhere": true }));
    assert!(app.row().is_null());
}
#[test]
fn comics_that_always_fail_do_not_keep_new_ones_from_being_tried() {
    let (app, server) = (App::new("fail"), Server::new());
    // Opening the folder wakes the copy worker after the background scan finishes.
    app.until("the first scan ends", |_| app.ask("looking", json!({}))["on"] == false);
    let bad = Says::Broken;
    server.has(&[("One", bad.clone()), ("Two", bad), ("Three", comic(3)), ("Four", comic(4))]);
    app.connect(&server);
    // Open and connect both wake the worker. Finish those empty turns before counting the first attempt.
    app.until("the initial worker stops", |_| !app.room().copying());
    app.keep_series();
    app.until("it gives up for now", |row| row["stuck"].is_string());
    assert!(app.files().is_empty());
    app.ask("resume", json!({}));
    app.until("the others come", |row| row["have"] == 2);
    assert_eq!(app.files(), ["Four.cbz", "Three.cbz"]);
}
#[test]
fn what_you_removed_is_left_out_and_said() {
    let (app, server) = (App::new("removed"), Server::new());
    server.has(&[("One", comic(1)), ("Two", comic(2))]);
    app.keep(&server);
    app.until("it's all here", Value::is_null);
    app.until("it's on the shelf", |_| place(&app).is_string());
    app.ask("remove", json!({ "id": place(&app), "everywhere": true }));
    app.keep(&server);
    let row = app.until("it ends", |row| row["over"] == true);
    assert_eq!((&row["have"], &row["comics"]), (&json!(0), &json!(2)), "{row}");
    assert!(row["stuck"].as_str().unwrap().starts_with("Left out 2 comics, because you removed them"), "{row}");
    assert!(app.files().is_empty());
}
#[test]
fn a_server_that_is_missing_things_for_a_moment_is_asked_again() {
    let (app, server) = (App::new("missing"), Server::new());
    server.has(&[("One", comic(1)), ("Two", comic(2))]);
    server.loses("Two");
    app.keep(&server);
    let row = app.until("it says so", |row| row["stuck"].is_string());
    assert_eq!((&row["over"], app.files().len()), (&json!(false), 1), "{row}");
    server.says("Two", comic(2));
    app.ask("resume", json!({}));
    app.until("it comes", Value::is_null);
    // One that's really gone ends, and says which.
    server.has(&[("One", comic(1)), ("Two", comic(2)), ("Three", comic(3))]);
    server.loses("Three");
    app.keep(&server);
    for _ in 0..super::run::MISSING {
        app.until("it says so", |row| row["stuck"].is_string() || row["over"] == true);
        app.ask("resume", json!({}));
        sleep(Duration::from_millis(200));
    }
    let row = app.until("it ends", |row| row["over"] == true);
    assert_eq!((&row["refused"][0]["title"], &row["have"]), (&json!("Three"), &json!(2)), "{row}");
}
#[test]
fn connecting_again_while_the_old_password_is_turned_away_is_enough() {
    let (app, server) = (App::new("late"), Server::new());
    server.has(&[("One", comic(1)), ("Two", Says::NoLater)]);
    app.keep(&server);
    app.until("the second is asked for", |row| row["have"] == 1 && row["label"] == "Two");
    // The answer to the old password is still on its way when the new one is written down.
    app.ask(
        "connect",
        json!({ "address": format!("{}/opds", server.at), "name": "Attic", "user": "mira", "password": "new" }),
    );
    server.says("Two", comic(2));
    app.until("it comes by itself", Value::is_null);
    assert_eq!(app.files().len(), 2);
}
/// What the server's page calls each comic in the series.
fn keeps(app: &App) -> Vec<Value> {
    let at = app.ask("browse", json!({ "at": "Attic" }))["folders"][0]["at"].clone();
    let books = app.ask("browse", json!({ "at": at }))["books"].clone();
    books.as_array().unwrap().iter().map(|book| book["keep"].clone()).collect()
}
fn landed(app: &App) -> Vec<Value> {
    app.ask("coming", json!({}))["landed"].as_array().unwrap().clone()
}
#[test]
fn a_series_says_which_comic_is_coming_and_how_far_it_is() {
    let (app, server) = (App::new("far"), Server::new());
    server.has(&[("One", comic(1)), ("Two", slowly(2)), ("Three", comic(3))]);
    app.keep(&server);
    let keeps = keeps(&app);
    let row = app.until("the second is on its way", |row| {
        row["now"] == keeps[1] && row["part"].as_f64().is_some_and(|part| part > 0.0)
    });
    assert_eq!((&row["now"], &row["whole"], landed(&app)), (&keeps[1], &json!(true), vec![keeps[0].clone()]));
    assert!(row["part"].as_f64().unwrap() < 1.0, "{row}");
    app.ask("remove", json!({ "id": row["place"], "everywhere": true }));
    assert!(landed(&app).is_empty(), "it isn't here any more");
}
#[test]
fn one_comic_can_be_left_out_of_a_series_that_goes_on() {
    let (app, server) = (App::new("skip"), Server::new());
    server.has(&[("One", comic(1)), ("Two", slowly(2)), ("Three", slowly(3)), ("Four", comic(4))]);
    app.keep(&server);
    let keeps = keeps(&app);
    let row = app.until("the second is on its way", |row| row["now"] == keeps[1] && app.half());
    let skip = |n: usize| app.ask("forget", json!({ "id": keeps[n], "of": row["id"] }))["forgotten"].clone();
    // One that's waiting, and the one that's arriving.
    assert_eq!((skip(2), skip(2), skip(1)), (json!(1), json!(0), json!(1)));
    let row = app.row();
    assert_eq!((&row["left"], &row["comics"]), (&json!([keeps[2], keeps[1]]), &json!(2)), "{row}");
    app.until("the rest comes", Value::is_null);
    assert_eq!((app.files(), app.half()), (vec!["Four.cbz".into(), "One.cbz".into()], false));
    // Asking for the series again brings them.
    server.says("Two", comic(2));
    server.says("Three", comic(3));
    app.keep_series();
    app.until("they come after all", |row| row.is_null() && app.files().len() == 4);
}
#[test]
fn stopping_and_starting_quickly_ends_with_what_you_asked_for_last() {
    let (app, server) = (App::new("quick"), Server::new());
    server.has(&[("One", slowly(1)), ("Two", comic(2))]);
    app.connect(&server);
    let at = app.ask("browse", json!({ "at": "Attic" }))["folders"][0]["at"].clone();
    let books = app.ask("browse", json!({ "at": at }))["books"].clone();
    let start = |n: usize| app.ask("keep", json!({ "at": at, "book": books[n]["book"] }));
    let stop = |n: usize| app.ask("forget", json!({ "id": books[n]["keep"] }));
    start(0);
    app.until("it's on its way", |_| app.half());
    start(1);
    let rows = app.ask("coming", json!({}))["coming"].as_array().unwrap().clone();
    assert_eq!((rows.len(), &rows[0]["group"]), (2, &rows[1]["group"]));
    for _ in 0..5 {
        stop(0);
        start(0);
    }
    stop(0);
    app.until("only the other one comes", |row| row.is_null() && app.files() == ["Two.cbz"] && !app.half());
    // Everything for one series can be stopped at once.
    start(0);
    assert_eq!(app.ask("hold", json!({ "id": rows[0]["group"] }))["paused"], 1);
    assert_eq!(app.ask("forget", json!({ "id": rows[0]["group"] }))["forgotten"], 1);
    assert!(app.row().is_null());
}
