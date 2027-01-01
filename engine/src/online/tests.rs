use super::*;
use std::os::unix::fs::PermissionsExt;

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Dir {
    fn new(file: Option<Value>) -> R<Self> {
        let dir = Self(std::env::temp_dir().join(format!("ferry-online-{}", getrandom::u64()?)));
        fs::create_dir(&dir.0)?;
        if let Some(file) = file {
            fs::write(dir.0.join(FILE), file.to_string())?;
        }
        Ok(dir)
    }
    /// Every question reads the file again, so each of these is also a restart.
    fn ask(&self, told: Value) -> R<Value> {
        answer(&self.0, &told)
    }
    fn rows(&self) -> R<Vec<Value>> {
        Ok(self.ask(json!({"list":true}))?.as_array().cloned().unwrap_or_default())
    }
    fn open(&self, id: &str, series: &str) -> R<Value> {
        self.ask(json!({"id":id,"count":12,"series":series}))
    }
}

#[test]
fn places_follow_the_book_and_choices_follow_the_series() -> R<()> {
    let d = Dir::new(None)?;
    let (b1, b2) = ("online/s1.series/b1", "online/s1.series/b2");
    let fresh = json!({"page":1,"marks":[],"way":"auto","looks":"","series":"","pairs":""});
    assert_eq!(d.open(b1, "Tide")?, fresh);
    d.ask(json!({"id":b1,"page":7}))?;
    assert_eq!(d.ask(json!({"id":b1,"page":3,"off":false}))?, json!([3]));
    d.ask(json!({"id":b1,"way":"rtl"}))?;
    d.ask(json!({"id":b1,"pairs":"plain"}))?;
    // The same book in a list of what's new, or on another page of the series, is the same book.
    let now = d.open("online/s1.latest/b1", "Tide")?;
    assert_eq!((&now["page"], &now["marks"], &now["way"]), (&json!(7), &json!([3]), &json!("rtl")));
    let next = d.open("online/s1.series-page-2/b2", "Tide")?;
    assert_eq!((&next["page"], &next["way"], &next["pairs"]), (&json!(1), &json!("rtl"), &json!("plain")));
    assert_eq!(d.open("online/s2.series/b1", "Tide")?, fresh, "another server is another place");
    d.ask(json!({"id":b2,"way":"auto"}))?;
    d.ask(json!({"id":b2,"pairs":""}))?;
    let now = d.open(b1, "Tide")?;
    assert_eq!((&now["way"], &now["pairs"]), (&json!("auto"), &json!("")));
    // A list that isn't a series says nothing about how its comics read.
    d.open("online/s1.latest/c1", "")?;
    d.ask(json!({"id":"online/s1.latest/c1","way":"rtl"}))?;
    assert_eq!(d.open("online/s1.latest/c2", "")?["way"], "auto");
    // One strip is enough to know a series by. One ordinary page isn't.
    d.ask(json!({"id":b1,"looks":"ltr"}))?;
    assert_eq!(d.open("online/s1.series/b3", "Tide")?["looks"], "");
    d.ask(json!({"id":b2,"looks":"down"}))?;
    assert_eq!(d.open("online/s1.series/b3", "Tide")?["looks"], "down");
    assert_eq!(d.open(b1, "Tide")?["looks"], "ltr");
    // Opening a chapter of one page isn't finishing it.
    d.ask(json!({"id":"online/s1.series/one","count":1,"series":"Tide"}))?;
    assert!(d.rows()?.iter().any(|row| row["id"] == "online/s1.series/one" && row["done"] == false));
    // The last page finishes it, and then it starts again.
    d.ask(json!({"id":b1,"page":12}))?;
    let now = d.open(b1, "Tide")?;
    assert_eq!((&now["page"], &now["marks"]), (&json!(1), &json!([3])));
    for bad in [json!({"page":0}), json!({"way":"sideways"}), json!({"off":true}), json!({"page":-1})] {
        let mut told = json!({"id":b1});
        told.as_object_mut().ok_or("an object")?.extend(bad.as_object().cloned().unwrap_or_default());
        assert!(d.ask(told).is_err());
    }
    for id in ["", "online", "online//b1", "shelf/s1.series/b1", "online/s1.series/b1/x", "online/s1.series"] {
        assert!(d.ask(json!({"id":id,"page":2})).is_err(), "{id}");
    }
    assert_eq!(fs::metadata(d.0.join(FILE))?.permissions().mode() & 0o777, 0o600);
    Ok(())
}

#[test]
fn a_list_goes_on_and_unread_keeps_bookmarks() -> R<()> {
    // Written before a series had a name or a next chapter.
    let old = json!({"page":6,"count":6,"done":true,"marks":[2],"title":"Chapter 1","series":"Attic","when":10});
    let d = Dir::new(Some(json!({"version":1,"ways":{},"chapters":{"online/s.a/b1":old}})))?;
    let all = d.rows()?;
    assert_eq!((&all[0]["series"], &all[0]["at"], all[0].get("next")), (&json!("Attic"), &json!(""), None));
    assert_eq!(all[0]["when"], json!(10.0 + APPLE));
    d.ask(json!({"id":"online/s.a/","home":{"at":"s.a","title":"Blue Hour"}}))?;
    assert_eq!(d.rows()?[0]["series"], "Blue Hour");
    // The last chapter of one page of the list goes on to the next page, which is the same series.
    let next = "online.b3.s.a.more";
    d.ask(json!({"id":"online/s.a/b2","count":20,"title":"Chapter 2","series":"Attic","next":next,"nextTitle":"Chapter 3"}))?;
    d.ask(json!({"id":"online/s.a/b2","page":7}))?;
    let first = d.rows()?[0].clone();
    assert_eq!((&first["id"], &first["page"], &first["done"]), (&json!("online/s.a/b2"), &json!(7), &json!(false)));
    assert_eq!((&first["next"], &first["nextTitle"]), (&json!(next), &json!("Chapter 3")));
    d.open("online/s.a.more/b3", "Attic")?;
    assert_eq!((&d.rows()?[0]["at"], &d.rows()?[0]["series"]), (&json!("s.a"), &json!("Blue Hour")));
    for book in ["b1", "b2"] {
        d.ask(json!({"id":format!("online/s.a/{book}"),"done":false}))?;
    }
    let all = d.rows()?;
    assert!(!all.iter().any(|row| row["id"] == "online/s.a/b2"));
    let marked = all.iter().find(|row| row["id"] == "online/s.a/b1").ok_or("unread lost a bookmark")?;
    assert_eq!((&marked["done"], &marked["when"]), (&json!(false), &json!(0.0)));
    d.ask(json!({"id":"online/s.a/b4","done":true,"count":12,"title":"Chapter 4"}))?;
    assert!(d.rows()?.iter().any(|row| row["id"] == "online/s.a/b4" && row["page"] == 12 && row["done"] == true));
    Ok(())
}

#[test]
fn both_of_the_earlier_files_still_open() -> R<()> {
    // Once for each book, and a direction by the name of its series.
    let d = Dir::new(Some(json!({"version":1,"ways":{"s/Tide":"rtl"},"chapters":{
        "s/b1":{"page":7,"count":12,"marks":[3],"series":"Tide","looks":"ltr","when":20},
        "s/b2":{"page":5,"count":5,"marks":[],"series":"Tide","looks":"","when":10}}})))?;
    assert!(d.rows()?.is_empty(), "it isn't known where it was listed until it's opened again");
    let now = d.ask(json!({"id":"online/s.a/b1","count":12,"series":"Tide","title":"Chapter 1"}))?;
    assert_eq!(now, json!({"page":7,"marks":[3],"way":"rtl","looks":"ltr","series":"","pairs":""}));
    d.ask(json!({"id":"online/s.a/","home":{"at":"s.a","title":"Tide"}}))?;
    assert_eq!((d.rows()?.len(), &d.rows()?[0]["at"]), (1, &json!("s.a")));
    // Once for each list, and a direction by the list.
    let d = Dir::new(Some(json!({"version":1,"ways":{"online/s.a":"down"},"pairs":{"online/s.a":"plain"},
        "homes":{"s.a":{"at":"s.a","title":"Tide"}},"chapters":{
        "online/s.a/b1":{"page":4,"count":9,"done":false,"marks":[2],"title":"Chapter 1","series":"Tide","when":10},
        "online/s.new/b1":{"page":6,"count":9,"done":false,"marks":[5],"title":"Tide 1","series":"New","when":30},
        "online/s.a/b2":{"page":9,"count":9,"done":true,"marks":[],"title":"Chapter 2","series":"Tide","when":20,
            "next":"online.b3.s.a.more","nextTitle":"Chapter 3"}}})))?;
    let all = d.rows()?;
    assert_eq!((&all[0]["id"], &all[1]["id"]), (&json!("online/s.a/b1"), &json!("online/s.a/b2")));
    assert_eq!((&all[0]["page"], &all[1]["done"], &all[1]["at"]), (&json!(6), &json!(true), &json!("s.a")));
    let now = d.ask(json!({"id":"online/s.a/b1","count":9,"series":"Tide"}))?;
    assert_eq!((&now["marks"], &now["way"], &now["pairs"]), (&json!([2, 5]), &json!("down"), &json!("plain")));
    assert_eq!(d.ask(json!({"id":"online/s.a.more/b3","count":9,"series":"Tide"}))?["way"], "down");
    // Met again in a list of what's new, it's still a chapter of its series.
    let now = d.ask(json!({"id":"online/s.new/b1","count":9,"series":"","title":"Tide 1","next":"online.z.s.new"}))?;
    assert_eq!((&now["page"], &now["way"]), (&json!(6), &json!("down")));
    let all = d.rows()?;
    let same = all.iter().find(|row| row["id"] == "online/s.a/b1").ok_or("it moved")?;
    assert_eq!((same.get("next"), &same["at"]), (None, &json!("s.a")));
    Ok(())
}

#[test]
fn nothing_is_written_over_or_dropped() -> R<()> {
    // Newer or damaged files are set aside, every time.
    let d = Dir::new(Some(json!({"version":2,"chapters":"elsewhere"})))?;
    assert_eq!(d.open("online/s1.series/b1", "Tide")?["page"], 1);
    assert_eq!(fs::read_to_string(d.0.join("online-old.json"))?, r#"{"version":2,"chapters":"elsewhere"}"#);
    fs::write(d.0.join(FILE), "{")?;
    d.open("online/s1.series/b1", "Tide")?;
    assert_eq!(fs::read_to_string(d.0.join("online-old.json-2"))?, "{");
    // One that can't be read is left alone, and it says so.
    let at = d.0.join(FILE);
    let was = fs::read(&at)?;
    fs::set_permissions(&at, fs::Permissions::from_mode(0o0))?;
    let denied = fs::read(&at).is_err(); // somebody running this as root can read anything
    assert!(!denied || d.open("online/s1.series/b1", "Tide").is_err());
    fs::set_permissions(&at, fs::Permissions::from_mode(0o600))?;
    assert!(!denied || fs::read(&at)? == was);
    // The app used to forget the oldest after 5,000 chapters, without saying so.
    let mut chapters = serde_json::Map::new();
    for n in 0..6000 {
        chapters.insert(format!("s/b{n}"), json!({"at":"s.a","page":2,"count":9,"marks":[],"when":n}));
    }
    let d = Dir::new(Some(json!({"version":1,"ways":{},"chapters":chapters})))?;
    d.ask(json!({"id":"online/s.a/new","count":9,"page":2}))?;
    assert_eq!(d.rows()?.len(), 6001);
    Ok(())
}
