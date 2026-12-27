//! Lists as the places they come from write them, brought in twice, on two devices, before and after the comic is here.
use super::*;
use crate::actions::find;
use crate::{answers::hex, shelf::spot};
use serde_json::Map;
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    path::PathBuf,
    thread,
};

mod old;
mod open;
mod restore;
mod tables;

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Home {
    fn new(name: &str) -> Home {
        let at = std::env::temp_dir().join(format!("ferry-history-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(at.join("comics")).unwrap();
        Home(at)
    }
    fn shelf(&self) -> Shelf {
        fs::create_dir_all(self.0.join("home")).unwrap();
        Shelf::open(&self.0.join("home"), &self.0.join("comics").canonicalize().unwrap()).unwrap()
    }
    fn ask(&self, name: &str, told: Value) -> R<Value> {
        let told: Map<String, Value> = told.as_object().unwrap().clone();
        let asked = Asked { folder: &self.0.join("comics"), home: &self.0.join("home"), told: &told, say: &|_| {} };
        Ok(find(name).unwrap().run(&asked)?.data)
    }
    fn file(&self, name: &str, raw: &[u8]) -> PathBuf {
        let at = self.0.join(name);
        fs::write(&at, raw).unwrap();
        at
    }
    /// New, moved on, the same, and left out.
    fn import(&self, raw: &[u8]) -> [u64; 4] {
        counts(&self.ask("import", json!({ "file": self.file("list", raw) })).unwrap())
    }
    fn resolve(&self, raw: &[u8], choice: &str) -> Value {
        let file = self.file("list", raw);
        let trial = self.ask("import", json!({"file":file,"try":true})).unwrap();
        assert_eq!(trial["uncertain"], 1);
        let key = trial["review"][0]["id"].as_str().unwrap();
        self.ask("import", json!({"file":file,"resolve":json!({key:choice}).to_string()})).unwrap()
    }
    /// What's remembered under this name.
    fn one(&self, words: &str) -> Value {
        let all = self.ask("remembered", json!({ "words": words })).unwrap();
        assert_eq!(all["all"], 1, "{all}");
        all["remembered"][0].clone()
    }
}
fn counts(said: &Value) -> [u64; 4] {
    ["new", "more", "same", "removed"].map(|name| said[name].as_u64().unwrap())
}

/// What two devices know, once each has heard the other.
fn swap(one: &Home, two: &Home) {
    let (a, b) = (one.shelf(), two.shelf());
    a.hear(&b.facts().unwrap()).unwrap();
    b.hear(&a.facts().unwrap()).unwrap();
    assert_eq!(a.facts().unwrap(), b.facts().unwrap());
}

fn number(mut n: u64) -> Vec<u8> {
    let mut out = vec![];
    while n > 127 {
        out.push((n & 127) as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out
}
fn n(field: u64, value: u64) -> Vec<u8> {
    [number(field << 3), number(value)].concat()
}
fn f(field: u64, value: f32) -> Vec<u8> {
    [number(field << 3 | 5), value.to_le_bytes().to_vec()].concat()
}
fn b(field: u64, value: impl AsRef<[u8]>) -> Vec<u8> {
    [number(field << 3 | 2), number(value.as_ref().len() as u64), value.as_ref().to_vec()].concat()
}
fn chapter(at: f32, read: bool) -> Vec<u8> {
    b(16, [b(1, "/c"), b(2, "Chapter"), n(4, read.into()), f(9, at)].concat())
}
fn gzip(raw: &[u8]) -> Vec<u8> {
    let squeezed = miniz_oxide::deflate::compress_to_vec(raw, 6);
    let head = [&[0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 3][..], b"list.xml\0"].concat();
    [head, squeezed, crc32fast::hash(raw).to_le_bytes().to_vec(), (raw.len() as u32).to_le_bytes().to_vec()].concat()
}
/// Three in the library, and one that was only looked at.
fn backup() -> Vec<u8> {
    let track = b(18, [n(1, 2), n(100, 30013), f(6, 12.0), f(8, 9.0), n(9, 1), n(10, 1_556_841_600_000)].concat());
    let dog = [n(1, 7), b(2, "/m/dog"), b(3, "Harbour Dog"), chapter(10.5, true), chapter(11.0, false), b(110, "mine")];
    let mars = [n(1, 7), b(2, "/m/mars"), b(3, "Mars Mail"), chapter(3.0, true), track];
    let new = [n(1, 7), b(2, "/m/new"), b(3, "Not Yet"), chapter(1.0, false)];
    let peek = [n(1, 7), b(2, "/m/peek"), b(3, "Only a Look"), n(100, 0)];
    [dog.concat(), mars.concat(), new.concat(), peek.concat()].map(|one| b(1, one)).concat()
}
fn xml(chapters: &str, status: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<!-- Created by XML Export -->\n<myanimelist><myinfo><user_id>1</user_id></myinfo>
        <manga><manga_mangadb_id>13</manga_mangadb_id><manga_title><![CDATA[Mars Mail & Co]]></manga_title>
        <my_read_chapters>{chapters}</my_read_chapters><my_start_date>2019-05-00</my_start_date>
        <my_finish_date>0000-00-00</my_finish_date><my_score>8</my_score><my_status>{status}</my_status></manga>
        <manga><manga_mangadb_id>0</manga_mangadb_id><manga_title>Lost</manga_title></manga></myanimelist>"
    )
}

#[test]
fn a_mihon_backup_says_what_you_read_and_how_far() {
    let home = Home::new("mihon");
    let at = home.file("a.tachibk", &gzip(&backup()));
    let said = home.ask("import", json!({ "file": at, "try": true })).unwrap();
    assert_eq!(
        (counts(&said), &said["from"], &said["scores"], &said["notes"]),
        ([3, 0, 0, 0], &json!("Mihon"), &json!(1), &json!(1))
    );
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0, "trying it changed something");
    assert_eq!(counts(&home.ask("import", json!({ "file": at })).unwrap()), [3, 0, 0, 0]);
    let dog = home.one("harbour dog");
    assert_eq!(
        (&dog["upto"], &dog["state"], &dog["links"]),
        (&json!("10.5"), &json!("reading"), &json!(["mihon/7:/m/dog"]))
    );
    let mars = home.one("mars mail");
    assert_eq!(mars["score"], "Mihon 9");
    assert_eq!(
        (&mars["upto"], &mars["began"], &mars["links"][0]),
        (&json!("12"), &json!("2019-05-03"), &json!("anilist:30013"))
    );
    assert_eq!(home.one("not yet")["state"], "want");
    // Again, squeezed or not, and nothing happens.
    assert_eq!(home.import(&backup()), [0, 0, 3, 0]);
}
#[test]
fn an_older_list_never_takes_back_what_you_did() {
    let home = Home::new("older");
    assert_eq!(home.import(xml("40", "Reading").as_bytes()), [1, 0, 0, 0]);
    let one = home.one("mars mail");
    assert_eq!(
        (&one["upto"], &one["began"], &one["ended"], &one["state"]),
        (&json!("40"), &json!("2019-05"), &Value::Null, &json!("reading"))
    );
    home.ask("remember", json!({ "id": one["id"], "title": "Mars Post", "upto": "50", "state": "dropped" })).unwrap();
    assert_eq!(home.import(xml("45", "Reading").as_bytes()), [0, 0, 1, 0]);
    let now = home.one("mars post");
    assert_eq!((&now["upto"], &now["state"]), (&json!("50"), &json!("dropped")));
    // One that knows more does move it on.
    assert_eq!(home.import(&gzip(xml("60", "Completed").as_bytes())), [0, 1, 0, 0]);
    let now = home.one("mars post");
    assert_eq!((&now["upto"], &now["state"]), (&json!("60"), &json!("finished")));
    // What you removed stays removed.
    home.ask("remember", json!({ "id": now["id"], "off": true })).unwrap();
    assert_eq!(home.import(xml("99", "Completed").as_bytes()), [0, 0, 0, 1]);
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0);
}
#[test]
fn a_name_alone_only_joins_two_when_you_say_so() {
    let home = Home::new("names");
    home.ask("remember", json!({ "title": "Mars Mail & Co", "upto": "2" })).unwrap();
    let id = home.one("mars")["id"].as_str().unwrap().to_owned();
    assert_eq!(counts(&home.resolve(xml("5", "Reading").as_bytes(), &id)), [0, 1, 0, 0]);
    // Another number at the same place is another comic.
    let other = xml("7", "Reading").replace(">13<", ">14<");
    assert_eq!(home.import(other.as_bytes()), [1, 0, 0, 0]);
    // Two have the name now, and the reader can keep a third separate.
    let third = b(1, [n(1, 7), b(2, "/m/x"), b(3, "Mars Mail & Co"), chapter(1.0, true)].concat());
    assert_eq!((counts(&home.resolve(&third, "new")), home.import(&third)), ([1, 0, 0, 0], [0, 0, 1, 0]));
}
#[test]
fn two_devices_given_the_same_list_remember_it_once() {
    let (one, two) = (Home::new("one"), Home::new("two"));
    one.import(&backup());
    two.import(&backup());
    two.import(xml("40", "Reading").as_bytes());
    swap(&one, &two);
    let (a, b) = (one.shelf(), two.shelf());
    assert_eq!((a.entries().unwrap().len(), b.entries().unwrap().len()), (4, 4));
}
#[test]
fn what_is_written_out_goes_back_in_whole() {
    let (one, two) = (Home::new("out"), Home::new("in"));
    one.import(&backup());
    let shelf = one.shelf();
    let page = [7u8; 32];
    let fact = |what: &str, spot, value: &str, at| Fact {
        about: page.to_vec(),
        what: what.into(),
        spot,
        value: value.into(),
        at,
    };
    let all = [
        fact("place", 0, "9", 5),
        fact("mark", 3, "1", 6),
        fact("gone", 0, "Mars\nOne", 7),
        fact("name", 0, "Mira's phone", 8),
    ];
    shelf.hear(&all).unwrap();
    let at = one.0.join("mine.json");
    assert_eq!(one.ask("export", json!({ "file": at })).unwrap()["remembered"], 3);
    assert!(one.ask("export", json!({ "file": at })).unwrap_err().to_string().contains("already"));
    let try_it = two.ask("import", json!({ "file": at, "try": true })).unwrap();
    assert!(two.shelf().facts().unwrap().is_empty());
    let did = two.ask("import", json!({ "file": at })).unwrap();
    assert_eq!(try_it["new"], did["new"]);
    assert_eq!(two.ask("import", json!({ "file": at })).unwrap()["new"], 0);
    // It removes nothing, and says nothing about your devices.
    let mut mine = shelf.facts().unwrap();
    mine.retain(|fact| fact.what != "gone" && fact.what != "name");
    assert_eq!(two.shelf().facts().unwrap(), mine);
    // A file from somebody else can't either, or win for ever.
    let bad = json!({ "ferry": "list", "version": 1, "facts": [
        [hex(&page), "gone", 0, "Mars\nOne", 9], [hex(b"private"), "private", 4, "", 9], [hex(&page), "place", 0, "2", 1i64 << 52]] });
    two.ask("import", json!({ "file": two.file("bad", &serde_json::to_vec(&bad).unwrap()) })).unwrap();
    let now = two.shelf().facts().unwrap();
    assert_eq!(now.len(), mine.len());
    assert!(now.iter().all(|fact| fact.at < 1 << 42), "{now:?}");
}
#[test]
fn a_file_that_is_something_else_says_so() {
    let home = Home::new("else");
    let whole = gzip(&backup());
    let cut = &whole[..whole.len() - 20];
    for (raw, says) in [
        (&b"hello"[..], "doesn't know"),
        (b"", "doesn't know"),
        (b"<html></html>", "doesn't know"),
        (b"{}", "doesn't know"),
        (cut, "damaged"),
    ] {
        let why = home.ask("import", json!({ "file": home.file("x", raw) })).unwrap_err().to_string();
        assert!(why.contains(says), "{why}");
    }
    let ends: Vec<_> = (0..backup().len()).map(|n| mihon::read(&backup()[..n])).collect();
    assert!(ends.into_iter().all(|one| one.is_ok()), "a file that's cut short is only an answer");
    for (told, says) in [
        (json!({}), "file"),
        (json!({ "from": "moon", "name": "mira" }), "anilist"),
        (json!({ "from": "anilist" }), "name"),
    ] {
        assert!(home.ask("import", told).unwrap_err().to_string().contains(says), "{says}");
    }
}
#[test]
fn anilist_is_asked_until_it_has_said_everything() {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let line = Line::new(&format!("http://{}", door.local_addr().unwrap()), None).unwrap();
    let one = |id: u64, title: &str, more: Value| {
        let mut one = json!({ "status": "CURRENT", "progress": 4, "score": 0, "notes": null, "startedAt": { "year": 2020, "month": 2, "day": null },
            "completedAt": { "year": null, "month": null, "day": null },
            "media": { "id": id, "idMal": 13, "type": "MANGA", "format": "MANGA", "title": { "userPreferred": title } } });
        one["media"].as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        one
    };
    let mars = one(30013, "Mars Mail", json!({}));
    let answers = [
        json!({ "data": { "manga": { "hasNextChunk": true, "lists": [{ "entries": [mars] }, { "entries": [mars] }] }, "anime": { "hasNextChunk": false, "lists": [] } } }),
        json!({ "data": { "manga": { "hasNextChunk": false, "lists": [{ "entries": [one(5, "A Long Book", json!({ "format": "NOVEL", "idMal": null }))] }] },
            "anime": { "hasNextChunk": false, "lists": [{ "entries": [one(6, "Night Train", json!({ "type": "ANIME", "format": "MOVIE" }))] }] } } }),
        // Half an answer isn't a short list.
        json!({ "errors": [{ "message": "busy" }], "data": { "manga": null, "anime": null } }),
    ];
    let asked = thread::spawn(move || {
        let mut all = vec![];
        for said in answers.iter().map(|one| Some(one.to_string())).chain([None]) {
            let (mut to, _) = door.accept().unwrap();
            let (mut from, mut long) = (BufReader::new(to.try_clone().unwrap()), 0);
            loop {
                let mut head = String::new();
                from.read_line(&mut head).unwrap();
                if let Some(n) = head.to_lowercase().strip_prefix("content-length:") {
                    long = n.trim().parse().unwrap();
                }
                if head.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; long];
            from.read_exact(&mut body).unwrap();
            all.push(serde_json::from_slice::<Value>(&body).unwrap()["variables"].clone());
            let (code, said) = said.map_or(("404 No", String::new()), |said| ("200 OK", said));
            write!(to, "HTTP/1.1 {code}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{said}", said.len()).unwrap();
        }
        all
    });
    let found = lists::anilist(&line, "mira").unwrap();
    let home = Home::new("anilist");
    assert_eq!(counts(&bring(&home.shelf(), found, false, 50, None).unwrap().data), [3, 0, 0, 0]);
    let mars = home.one("mars");
    assert_eq!(
        (&mars["links"], &mars["began"], &mars["upto"]),
        (&json!(["anilist:30013", "mal/manga:13"]), &json!("2020-02"), &json!("4"))
    );
    assert_eq!([home.one("long book")["kind"].clone(), home.one("night train")["kind"].clone()], ["book", "film"]);
    // MyAnimeList calls it something else, and it's still the same one.
    assert_eq!(home.import(xml("40", "Reading").as_bytes()), [0, 1, 0, 0]);
    assert!(lists::anilist(&line, "half").unwrap_err().to_string().contains("only gave part"));
    assert!(lists::anilist(&line, "nobody").unwrap_err().to_string().contains("doesn't know “nobody”"));
    assert_eq!(
        asked.join().unwrap(),
        [
            json!({ "n": "mira", "c": 1 }),
            json!({ "n": "mira", "c": 2 }),
            json!({ "n": "half", "c": 1 }),
            json!({ "n": "nobody", "c": 1 })
        ]
    );
}

/// A file can come from anybody, and be cut short anywhere.
mod odd_files {
    use super::*;
    use proptest::{collection::vec, prelude::*};
    proptest! {
        #[test]
        fn nothing_in_one_can_stop_ferry(raw in vec(any::<u8>(), 0..400), cuts in vec((any::<prop::sample::Index>(), any::<u8>()), 0..6), end in any::<prop::sample::Index>()) {
            let _ = (unzip(&raw), read(&raw), out::read(&raw));
            let _ = unzip(&[&[0x1f, 0x8b, 8][..], &raw].concat());
            for mut whole in [backup(), xml("12", "Reading").into_bytes()] {
                for (at, byte) in &cuts {
                    let n = at.index(whole.len());
                    whole[n] = *byte;
                }
                whole.truncate(end.index(whole.len()) + 1);
                let _ = read(&whole);
            }
        }
    }
}
