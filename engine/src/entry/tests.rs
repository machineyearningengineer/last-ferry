use super::*;
use crate::actions::find;
use ferry_core::archive::Writer;
use serde_json::Map;
use std::path::PathBuf;

mod place;

pub(crate) struct Home(pub(crate) PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// A page with something of its own in it, whole to its end.
pub(crate) fn page(n: u8) -> Vec<u8> {
    let start = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0\x08\0\0\0\0\0\0\0\0\0\0\0\x63IDAT";
    [&start[..], &[n; 103], b"\0\0\0\0IEND\0\0\0\0"].concat()
}
impl Home {
    pub(crate) fn new(name: &str) -> Home {
        let at = std::env::temp_dir().join(format!("ferry-entry-{name}-{}", std::process::id()));
        std::fs::create_dir_all(at.join("comics")).unwrap();
        Home(at)
    }
    pub(crate) fn ask(&self, name: &str, told: Value) -> R<Value> {
        Ok(self.answer(name, told)?.data)
    }
    pub(crate) fn answer(&self, name: &str, told: Value) -> R<Answer> {
        let told: Map<String, Value> = told.as_object().unwrap().clone();
        let asked = Asked { folder: &self.0.join("comics"), home: &self.0.join("home"), told: &told, say: &|_| {} };
        find(name).unwrap().run(&asked)
    }
    /// A comic with one page of its own.
    pub(crate) fn put(&self, name: &str, n: u8) {
        self.put_as(name, n, None);
    }
    /// The same, with what its own file says the series is.
    fn put_as(&self, name: &str, n: u8, series: Option<&str>) {
        self.put_with(name, n, series.map(|series| format!("<Series>{series}</Series>")).as_deref());
    }
    /// The same, with anything its own file says.
    pub(crate) fn put_with(&self, name: &str, n: u8, said: Option<&str>) {
        let at = self.0.join("comics").join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        let page = page(n);
        let mut zip = Writer::default();
        let mut file = zip.add("1.png", &page).unwrap();
        file.extend(&page);
        if let Some(said) = said {
            let info = format!("<ComicInfo>{said}</ComicInfo>");
            file.extend(zip.add("ComicInfo.xml", info.as_bytes()).unwrap());
            file.extend(info.as_bytes());
        }
        file.extend(zip.finish().unwrap());
        std::fs::write(at, file).unwrap();
    }
    /// The `id` of each series, by its title.
    pub(crate) fn series(&self) -> BTreeMap<String, Value> {
        self.ask("look", json!({})).unwrap();
        let all = self.ask("series", json!({})).unwrap();
        let one = |one: &Value| (one["title"].as_str().unwrap().into(), one["id"].clone());
        all["series"].as_array().unwrap().iter().map(one).collect()
    }
    fn say(&self, told: Value) -> Value {
        self.ask("remember", told).unwrap()
    }
    fn wrong(&self, told: Value) -> String {
        self.ask("remember", told).unwrap_err().to_string()
    }
    fn titles(&self, told: Value) -> Vec<String> {
        let all = self.ask("remembered", told).unwrap();
        all["remembered"].as_array().unwrap().iter().map(|one| one["title"].as_str().unwrap().into()).collect()
    }
}

#[test]
fn saying_it_again_changes_it() {
    let home = Home::new("again");
    let one = home.say(json!({ "title": "One Piece", "upto": "043.50", "link": "anilist:30013", "began": "2019-05" }));
    assert_eq!((&one["did"], &one["kind"], &one["upto"]), (&json!("made"), &json!("comic"), &json!("43.5")));
    // By its name, however it's typed. That doesn't change how it's written.
    let two = home.say(json!({ "title": "one piece", "upto": "44", "began": "" }));
    assert_eq!(
        [&two["did"], &two["title"], &two["upto"], &two["began"]],
        [&json!("changed"), &one["title"], &json!("44"), &Value::Null]
    );
    assert_eq!(two["id"], one["id"]);
    // By its link, and then the title is a new one.
    assert_eq!(home.say(json!({ "link": "anilist:30013", "title": "ワンピース" }))["title"], "ワンピース");
    // A film that's called the same is another thing, and so is one that's known by another number.
    assert_eq!(home.say(json!({ "title": "ワンピース", "kind": "film" }))["did"], "made");
    assert_eq!(home.say(json!({ "title": "ワンピース", "link": "anilist:5" }))["did"], "made");
    assert_eq!(home.titles(json!({})).len(), 3);
    assert_eq!(home.titles(json!({ "kind": "film" })).len(), 1);
    let two = home.wrong(json!({ "title": "ワンピース", "upto": "1" }));
    assert!(two.contains("Say which") && two.contains(one["id"].as_str().unwrap()), "{two}");
    // A second one, on purpose.
    assert_eq!(home.say(json!({ "title": "ワンピース", "another": true }))["did"], "made");
}

#[test]
fn what_you_remove_can_come_back() {
    let home = Home::new("off");
    let one = home.say(json!({ "title": "Garden", "link": "mal/manga:13", "upto": "3" }));
    assert_eq!(home.say(json!({ "title": "garden", "off": true }))["did"], "removed");
    assert!(home.titles(json!({})).is_empty());
    assert_eq!(home.titles(json!({ "off": true })), ["Garden"]);
    assert!(home.wrong(json!({ "id": one["id"], "upto": "4" })).contains("`back`"));
    assert!(home.wrong(json!({ "title": "garden", "off": true })).contains("don't remember"));
    let back = home.say(json!({ "title": "garden", "back": true }));
    assert_eq!([&back["did"], &back["upto"], &back["id"]], [&json!("back"), &json!("3"), &one["id"]]);
    // Adding it again from the same link is the same one.
    home.say(json!({ "id": one["id"], "off": true }));
    assert_eq!(home.say(json!({ "title": "Garden", "link": "mal/manga:13" }))["id"], one["id"]);
    // Without the link it's told apart from whatever has it next.
    assert_eq!(home.say(json!({ "id": one["id"], "link": "mal/manga:" }))["links"], json!([]));
    let next = home.say(json!({ "title": "Something else", "link": "mal/manga:13" }));
    assert!(next["did"] == "made" && next["id"] != one["id"]);
}

#[test]
fn the_better_guess_is_the_one_called_that_here() {
    let home = Home::new("guess");
    home.put_as("Garden (Komga)/1.cbz", 1, Some("Garden"));
    home.series();
    home.put("Garden/1.cbz", 2);
    home.series();
    let one = home.say(json!({ "title": "Garden", "upto": "1" }));
    let names: Vec<&str> = one["maybe"].as_array().unwrap().iter().map(|one| one["title"].as_str().unwrap()).collect();
    assert_eq!(names, ["Garden", "Garden (Komga)"]);
}

#[test]
fn a_series_here_can_be_one_of_them() {
    let home = Home::new("series");
    for (n, name) in ["Garden/1.cbz", "Garden/2.cbz", "Boats/1.cbz", "Boats/2.cbz"].into_iter().enumerate() {
        home.put(name, n as u8);
    }
    let all = home.series();
    let (garden, boats) = (&all["Garden"], &all["Boats"]);
    let ids = |told: &Value, what: &str| -> Vec<Value> {
        told[what].as_array().unwrap().iter().map(|one| one["id"].clone()).collect()
    };
    // The same name is only a guess.
    let one = home.say(json!({ "title": "garden", "upto": "1" }));
    assert_eq!((ids(&one, "series"), ids(&one, "maybe")), (vec![], vec![garden.clone()]));
    assert_eq!(home.titles(json!({ "maybe": true })).len(), 1);
    let one = home.say(json!({ "id": one["id"], "series": garden }));
    assert_eq!((ids(&one, "series"), ids(&one, "maybe")), (vec![garden.clone()], vec![]));
    assert!(home.titles(json!({ "maybe": true })).is_empty());
    // From then on the series finds it, and a new chapter changes nothing.
    home.put("Garden/3.cbz", 9);
    assert_eq!(home.series().len(), 2);
    assert_eq!(home.say(json!({ "series": garden, "upto": "3" }))["id"], one["id"]);
    assert_eq!(home.titles(json!({ "series": garden })), ["garden"]);
    assert!(home.titles(json!({ "series": boats })).is_empty());
    // A guess that's wrong is said once, and a new chapter doesn't bring it back.
    let film = home.say(json!({ "title": "Boats", "kind": "film", "link": "x:1" }));
    assert_eq!(ids(&film, "maybe"), std::slice::from_ref(boats));
    let film = home.say(json!({ "id": film["id"], "not": boats }));
    home.put("Boats/3.cbz", 10);
    home.series();
    assert_eq!((ids(&film, "maybe"), ids(&home.say(json!({ "link": "x:1" })), "maybe")), (vec![], vec![]));
    assert_eq!(ids(&home.say(json!({ "link": "x:1", "series": boats })), "series"), std::slice::from_ref(boats));
    home.say(json!({ "link": "x:1", "not": boats }));
    // One you say nothing else about has the series' own name.
    let two = home.say(json!({ "series": boats }));
    assert_eq!([&two["did"], &two["title"]], ["made", "Boats"]);
    // It's only ever one thing, and the last you said is the one.
    let two = home.say(json!({ "id": two["id"], "series": garden }));
    assert_eq!(ids(&two, "series").len(), 2);
    assert!(ids(&home.say(json!({ "id": one["id"] })), "series").is_empty());
    let two = home.say(json!({ "not": garden }));
    assert_eq!(ids(&two, "series"), std::slice::from_ref(boats));
    assert!(home.titles(json!({ "series": garden })).is_empty());
    // Saying what a series isn't makes nothing new.
    assert!(home.wrong(json!({ "title": "Else", "not": garden })).contains("don't remember"));
    // Removed, it's about nothing here. Back, it's what it was.
    home.say(json!({ "id": two["id"], "off": true }));
    assert!(home.titles(json!({ "series": boats })).is_empty());
    assert_eq!(ids(&home.say(json!({ "id": two["id"], "back": true })), "series"), std::slice::from_ref(boats));
}

#[test]
fn a_long_list_comes_in_parts() {
    let home = Home::new("parts");
    (0..5).for_each(|n| drop(home.say(json!({ "title": format!("Thing {n}") }))));
    home.say(json!({ "title": "thing 0", "upto": "1" }));
    // Said again, and nothing changed.
    home.say(json!({ "title": "thing 3" }));
    let first = home.ask("remembered", json!({ "most": 2 })).unwrap();
    assert_eq!((&first["remembered"][0]["title"], &first["all"]), (&json!("Thing 0"), &json!(5)));
    let rest = home.titles(json!({ "after": first["next"] }));
    assert_eq!(rest, ["Thing 3", "Thing 2", "Thing 1"]);
    // The last one it gave has moved on since. Nothing older is missed.
    home.say(json!({ "title": "thing 4", "upto": "2" }));
    assert_eq!(home.titles(json!({ "after": first["next"] })), ["Thing 3", "Thing 2", "Thing 1"]);
    assert_eq!(home.titles(json!({ "words": "4" })), ["Thing 4"]);
    assert!(home.ask("remembered", json!({ "after": "x" })).is_err());
}

#[test]
fn what_makes_no_sense_is_refused() {
    let home = Home::new("sense");
    for told in [
        json!({}),
        json!({ "title": "  " }),
        json!({ "title": "a", "link": "https://anilist.co/manga/30013" }),
        json!({ "title": "a", "link": "30013" }),
        json!({ "title": "a", "kind": "two words" }),
        json!({ "title": "a", "upto": "chapter 3" }),
        json!({ "title": "a", "upto": "1.2.3" }),
        json!({ "title": "a", "ended": "2019-02-29" }),
        json!({ "title": "a", "ended": "19-02" }),
        json!({ "title": "a", "off": true, "back": true }),
        json!({ "id": "00", "upto": "1" }),
        json!({ "series": "4142" }),
    ] {
        assert!(home.ask("remember", told.clone()).is_err(), "{told}");
    }
    assert!(home.titles(json!({})).is_empty(), "something refused was kept");
    assert_eq!(date("2020-02-29").unwrap(), "2020-02-29");
    assert_eq!([upto("0").unwrap(), upto("007.0").unwrap()], ["0", "7"]);
    // As much as another device takes, and never half a letter.
    assert!(title(&"が".repeat(400)).len() <= 500 && title(&"が".repeat(400)).ends_with('が'));
}

#[test]
fn an_import_can_find_a_tagged_folder_that_arrives_later_without_claiming_it() {
    let home = Home::new("labels");
    let file = home.0.join("list.csv");
    std::fs::write(&file, "title,kind,status\nNight Garden,comic,reading\nSea Glass [en],comic,finished\n").unwrap();
    assert_eq!(home.ask("import", json!({"file":file})).unwrap()["new"], 2);
    let asks = || home.ask("remembered", json!({"maybe":true})).unwrap()["remembered"].clone();
    assert_eq!(asks(), json!([]));
    home.put("Night Garden (Komga)/1.cbz", 1);
    home.put("Night Garden 2/1.cbz", 2);
    home.put("Night Garden (Side Stories)/1.cbz", 3);
    home.put("Sea Glass/1.cbz", 4);
    let all = home.series();
    let found = asks();
    let mut rows = found.as_array().unwrap().clone();
    rows.sort_by_key(|row| row["title"].as_str().unwrap().to_owned());
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r["series"] == json!([])));
    let garden = &all["Night Garden (Komga)"];
    assert_eq!(rows[0]["maybe"][0]["id"], *garden);
    assert_eq!(rows[1]["maybe"][0]["id"], all["Sea Glass"]);
    home.say(json!({"id":rows[0]["id"], "not":garden}));
    home.say(json!({"id":rows[1]["id"], "series":all["Sea Glass"]}));
    home.put("Night Garden (Komga)/2.cbz", 5);
    home.series();
    assert_eq!(asks(), json!([]));
}

#[test]
fn a_label_never_breaks_a_tie_or_displaces_an_exact_name() {
    let home = Home::new("label-tie");
    home.put("Night Garden [en]/1.cbz", 1);
    home.put("Night Garden [fr]/1.cbz", 2);
    home.series();
    let one = home.say(json!({"title":"Night Garden", "kind":"comic"}));
    assert_eq!(one["maybe"], json!([]));
    home.put("Night Garden/1.cbz", 3);
    let exact = home.series()["Night Garden"].clone();
    let now = home.ask("remembered", json!({"maybe":true})).unwrap();
    assert_eq!(now["remembered"][0]["maybe"], json!([{"id":exact,"title":"Night Garden"}]));
}

#[test]
fn a_sequel_a_subtitle_and_a_film_do_not_match_by_label() {
    let home = Home::new("other-works");
    home.put("Garden 2/1.cbz", 1);
    home.put("Harbour (Side Stories)/1.cbz", 2);
    home.put("Lantern [en]/1.cbz", 3);
    home.put("Blue [fr]/1.cbz", 4);
    home.series();
    for (title, kind) in [("Garden", "comic"), ("Harbour", "comic"), ("Lantern", "film"), ("Blue [en]", "comic")] {
        assert_eq!(home.say(json!({"title":title,"kind":kind}))["maybe"], json!([]));
    }
}

mod changes;
