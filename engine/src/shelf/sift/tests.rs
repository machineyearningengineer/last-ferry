use super::*;
use crate::entry::tests::Home;
use serde_json::{Value as Json, json};
use std::time::{Duration, SystemTime};

pub(in crate::shelf) fn titles(home: &Home, told: Json) -> Vec<String> {
    let (mut all, mut after) = (vec![], Json::Null);
    loop {
        let mut told = told.clone();
        told["most"] = 2.into();
        if after.is_string() {
            told["after"] = after;
        }
        let some = home.ask("series", told).unwrap();
        all.extend(some["series"].as_array().unwrap().iter().map(|one| one["title"].as_str().unwrap().to_string()));
        after = some["next"].clone();
        if after.is_null() {
            return all;
        }
    }
}
/// Each has one page, so getting there finishes it, unless you only jumped there.
pub(in crate::shelf) fn read(home: &Home, id: &Json, skipped: bool) {
    let works = home.ask("shelf", json!({ "series": id })).unwrap();
    home.ask("read", json!({ "release": works["works"][0]["release"], "page": 1, "skipped": skipped })).unwrap();
}

/// Every way of asking for part of a big shelf nobody has read, twice, so the second one starts in the middle.
pub(crate) fn every_way(shelf: &Shelf) {
    for sort in Sort::ALL {
        for stage in [None].into_iter().chain(Stage::ALL.map(Some)) {
            for saved in [false, true] {
                let sift = Sift { stage, saved, sort, asks: Asks::default(), sees: Sees::You };
                let (first, end) = shelf.sifted(&sift, &[], 5).unwrap();
                assert_eq!(first.len(), if stage.is_none_or(|stage| stage == Stage::New) { 5 } else { 0 }, "{sift:?}");
                let second = end.map(|end| shelf.sifted(&sift, &end, 5).unwrap().0).unwrap_or_default();
                assert_eq!(second.len(), first.len(), "{sift:?}");
                assert!(second.iter().all(|s| first.iter().all(|f| f.id != s.id)), "{sift:?}");
            }
        }
    }
    for (says, n) in
        [("is:new", 61), ("-tag:none", 61), ("-added:year is:new", 61), ("is:read", 0), ("lang:xx by:me", 0)]
    {
        assert_eq!(shelf.how_many(&Asks::read(says)).unwrap(), n, "{says}");
    }
    assert_eq!(shelf.staged().unwrap(), ([61, 0, 0], 0));
}

#[test]
fn a_part_of_the_shelf_in_the_order_you_want() {
    let home = Home::new("sift");
    for (n, name) in ["Ash", "Birch", "Cedar", "Elm", "Fir"].into_iter().enumerate() {
        let at = format!("{name}/1.cbz");
        home.put(&at, n as u8 * 3);
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + (7 - n as u64) % 5);
        std::fs::File::options().write(true).open(home.0.join("comics").join(&at)).unwrap().set_modified(when).unwrap();
    }
    home.put("Ash/2.cbz", 40);
    let ids = home.series();
    home.ask("state", json!({})).unwrap();
    assert_eq!(titles(&home, json!({})), ["Ash", "Birch", "Cedar", "Elm", "Fir"]);
    assert_eq!(titles(&home, json!({ "only": "new" })).len(), 5);

    // One chapter of two, the whole of one, and one that's only begun.
    read(&home, &ids["Ash"], false);
    read(&home, &ids["Elm"], false);
    read(&home, &ids["Cedar"], true);
    assert_eq!(titles(&home, json!({ "only": "reading" })), ["Ash", "Cedar"]);
    assert_eq!(titles(&home, json!({ "only": "reading", "sort": "opened" })), ["Cedar", "Ash"]);
    assert_eq!(titles(&home, json!({ "only": "read" })), ["Elm"]);
    assert_eq!(titles(&home, json!({ "only": "new" })), ["Birch", "Fir"]);
    assert_eq!(titles(&home, json!({ "sort": "opened" }))[..3], ["Cedar", "Elm", "Ash"]);
    assert_eq!(titles(&home, json!({ "sort": "opened" })).len(), 5, "the ones you never opened come after");
    let state = home.ask("state", json!({})).unwrap();
    let counts = ["new", "reading", "read", "lacking"].map(|name| state[name].as_u64().unwrap());
    assert_eq!(counts, [2, 2, 1, 0]);
    assert_eq!(titles(&home, json!({ "saved": true })).len(), 5);

    // Ash had something come last. The rest are by when their files were written.
    assert_eq!(titles(&home, json!({ "sort": "added" })), ["Ash", "Elm", "Fir", "Birch", "Cedar"]);

    // As if you never opened it, so it hasn't been started.
    let works = home.ask("shelf", json!({ "series": ids["Cedar"] })).unwrap();
    home.ask("read", json!({ "release": works["works"][0]["release"], "off": true })).unwrap();
    assert_eq!(titles(&home, json!({ "only": "new" })), ["Birch", "Cedar", "Fir"]);

    let wrong = |told| home.ask("series", told).unwrap_err().to_string();
    assert_eq!(wrong(json!({ "only": "old" })), "`only` is new, reading or read");
    assert!(wrong(json!({ "sort": "opened", "after": "00" })).contains("earlier answer"));
}
