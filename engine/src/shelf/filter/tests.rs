use super::super::sift::tests::{read, titles};
use super::*;
use crate::entry::tests::Home;
use serde_json::{Value, json};

#[test]
fn what_you_type_is_what_it_means() {
    let asks = Asks::read(r#"night tag:"Rainy days",slow -is:READ Re:Zero added:2026-12"#);
    assert_eq!(asks.words, "night Re:Zero");
    let text: Vec<_> = asks.all.iter().map(Filter::text).collect();
    assert_eq!(text, [r#"tag:"Rainy days",slow"#, "-is:read", "added:2026-12"]);
    assert_eq!(Asks::read(&text.join(" ")).all, asks.all, "writing it down and reading it back changes nothing");
    // A phone types these quotes by itself.
    assert_eq!(Asks::read("tag:“Rainy days”").all[0].any, ["Rainy days"]);
    // Half typed, or something it can't be.
    let odd = Asks::read("tag: is:good opened:12-2026 is:new");
    assert_eq!((odd.all.len(), odd.odd.len()), (1, 3));
    assert_eq!(odd.odd[1], "`is:` can be new, reading, read, unread, updated, saved, private, nocopy");
    assert_eq!(Asks::read("  "), Asks::default());
}

#[test]
fn each_filter_does_what_it_says() {
    let home = Home::new("filter");
    let info = |tags: &str, by: &str, lang: &str| {
        format!("<Tags>{tags}</Tags><Writer>{by}</Writer><LanguageISO>{lang}</LanguageISO>")
    };
    home.put_with("Ash/1.cbz", 1, Some(&info("Horror, Slow", "Kentaro Mori", "en")));
    home.put_with("Birch/1.cbz", 2, Some(&info("Horror", "Ann Lee", "pt-BR")));
    home.put_with("Cedar/1.cbz", 3, Some(&info("Slow", "Ann Lee", "ja")));
    home.put("Elm/1.cbz", 4);
    home.put("Elm/2.cbz", 5);
    let ids = home.series();
    read(&home, &ids["Ash"], false);
    read(&home, &ids["Elm"], false);
    home.ask("rate", json!({ "series": ids["Ash"], "as": "loved" })).unwrap();
    home.ask("pile", json!({ "name": "Later on", "series": ids["Cedar"] })).unwrap();
    let is = |says: &str| titles(&home, json!({ "where": says })).join(" ");
    for (says, want) in [
        ("tag:horror", "Ash Birch"),
        ("tag:horror tag:slow", "Ash"),
        ("tag:horror,slow", "Ash Birch Cedar"),
        ("-tag:horror", "Cedar Elm"),
        ("tag:hor", ""),
        ("is:read", "Ash"),
        ("is:unread", "Birch Cedar Elm"),
        ("is:new,reading", "Birch Cedar Elm"),
        ("is:saved -is:new", "Ash Elm"),
        ("rated:loved", "Ash"),
        ("rated:none", "Birch Cedar Elm"),
        ("by:lee", "Birch Cedar"),
        ("by:\"ann lee\" lang:pt", "Birch"),
        ("lang:ja,en", "Ash Cedar"),
        ("pile:\"later on\"", "Cedar"),
        ("added:today", "Ash Birch Cedar Elm"),
        ("added:1999", ""),
        ("opened:week", "Ash Elm"),
        ("-opened:year", "Birch Cedar"),
        ("bir", "Birch"),
        ("lee -tag:horror", "Cedar"),
        ("is:private", ""),
    ] {
        assert_eq!(is(says), want, "{says}");
    }
    let sorted = titles(&home, json!({ "where": "is:saved", "sort": "opened" }));
    assert_eq!(sorted[..2], ["Elm", "Ash"]);
    let sorted = titles(&home, json!({ "where": "tag:slow,horror", "sort": "opened" }));
    assert_eq!((sorted[0].as_str(), sorted.len()), ("Ash", 3), "a screen at a time, with nothing twice");
    assert_eq!(titles(&home, json!({ "where": "tag:horror", "only": "new" })), ["Birch"]);
    // What it can't be is left out and said, and the rest still counts.
    let odd = home.ask("series", json!({ "where": "is:good tag:horror ash" })).unwrap();
    assert_eq!(odd["series"].as_array().map(Vec::len), Some(1));
    assert_eq!((&odd["words"], &odd["where"][0]["text"]), (&json!("ash"), &json!("tag:horror")));
    assert!(odd["odd"][0].as_str().unwrap().starts_with("`is:` can be new"));
    assert_eq!(home.ask("series", json!({})).unwrap().get("where"), None::<&Value>);
}

#[test]
fn a_new_chapter_of_something_you_read_is_found_until_you_read_it() {
    let home = Home::new("updated");
    let dated = |at: &str, n: u8, ahead: bool| {
        home.put(at, n);
        let hour = std::time::Duration::from_secs(3600);
        let now = std::time::SystemTime::now();
        let file = std::fs::File::options().write(true).open(home.0.join("comics").join(at)).unwrap();
        file.set_modified(if ahead { now + hour } else { now - hour }).unwrap();
    };
    let count = || home.ask("state", json!({})).unwrap()["updated"].as_u64().unwrap();
    let updated = || titles(&home, json!({ "where": "is:updated" }));
    for (n, at) in ["Ash/1.cbz", "Ash/2.cbz", "Birch/1.cbz", "Cedar/1.cbz"].into_iter().enumerate() {
        dated(at, n as u8 + 1, false);
    }
    let ids = home.series();
    read(&home, &ids["Ash"], false);
    read(&home, &ids["Birch"], false);
    assert_eq!((updated(), count()), (vec![], 0), "what was here when you read isn't new");
    // Birch was finished, and Cedar was never opened.
    dated("Birch/2.cbz", 11, true);
    dated("Cedar/2.cbz", 12, true);
    // Another edition of a chapter you had.
    dated("Ash/2 [Red].cbz", 13, true);
    home.series();
    assert_eq!((updated(), count()), (vec!["Birch".into()], 1));
    assert_eq!(titles(&home, json!({ "where": "is:reading -is:updated" })), ["Ash"]);
    let works = home.ask("shelf", json!({ "series": ids["Birch"] })).unwrap();
    home.ask("read", json!({ "release": works["works"][1]["release"], "page": 1 })).unwrap();
    assert_eq!((updated(), count()), (vec![], 0), "you've read it");
}

#[test]
fn menus_keep_the_query_and_move_one_choice_between_include_and_exclude() {
    let home = Home::new("visual-filters");
    home.put_with(
        "A/1.cbz",
        1,
        Some("<Translator>Blue Moon</Translator><Tags>Sea, Ice</Tags><LanguageISO>en</LanguageISO>"),
    );
    home.put_with(
        "B/1.cbz",
        2,
        Some("<Writer>Blue Moon</Writer><Translator>Red</Translator><Tags>Ice</Tags><LanguageISO>ja</LanguageISO>"),
    );
    home.put_with("C/1.cbz", 3, Some("<Translator>Red</Translator><Tags>Sun</Tags><LanguageISO>pt-BR</LanguageISO>"));
    home.series();
    let query = |where_: &str| home.ask("series", json!({"where":where_,"filters":true,"most":1})).unwrap();
    let click = |where_: &str, kind: &str, word: &str, how: &str| {
        let it = query(where_);
        let option = it["filters"][kind].as_array().unwrap().iter().find(|o| o["value"] == word).unwrap();
        option[how].as_str().unwrap().to_string()
    };
    let translators = click("", "translators", "Blue Moon", "include");
    assert_eq!(translators, r#"translator:"Blue Moon""#);
    assert_eq!(query(&translators)["count"], 1, "the writer isn't the translator");
    let both = click(&translators, "translators", "Red", "include");
    assert_eq!(query(&both)["count"], 3);
    let red = click(&both, "translators", "Blue Moon", "exclude");
    assert_eq!(query(&red)["count"], 2);
    let langs = click("lang:en", "languages", "ja", "include");
    assert_eq!(langs, "lang:en,ja");
    assert_eq!(query(&langs)["count"], 2);
    let one = click(&langs, "languages", "ja", "exclude");
    assert_eq!(one, "lang:en -lang:ja");
    let two = click(&one, "languages", "pt-br", "exclude");
    assert_eq!(two, "lang:en -lang:ja -lang:pt-br");
    assert_eq!(query(&two)["count"], 1);
    let keep = click("-tag:Sun -tag:Sea", "tags", "Ice", "include");
    assert_eq!(query(&keep)["series"][0]["title"], "B");
    let text = click("tag:Sea,Ice -tag:Sun Moon", "tags", "Sea", "exclude");
    assert_eq!(text, "tag:Ice -tag:Sun -tag:Sea Moon");
}
