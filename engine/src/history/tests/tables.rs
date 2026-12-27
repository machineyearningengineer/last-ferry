//! Every fixture here is invented. The same action is used for preview, the command line and the app.
use super::*;

#[test]
fn goodreads_keeps_your_score_and_stays_put() {
    let home = Home::new("goodreads");
    let raw = b"\xef\xbb\xbfBook Id,Title,Author,My Rating,Average Rating,Date Read,Exclusive Shelf,My Review\r\n10,\"Blue, \"\"Grey\"\"\",A,4,1.2,2024/02/29,read,\"two\r\nlines\"\r\n11,Grove,B,0,4.5,,to-read,\r\n12,Harbour,B,2,3,,currently-reading,";
    let file = home.file("books.csv", raw);
    let trial = home.ask("import", json!({"file":file, "try":true})).unwrap();
    assert_eq!(trial["from"], "Goodreads");
    assert_eq!((trial["scores"].as_u64(), trial["notes"].as_u64()), (Some(2), Some(1)));
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0);
    assert_eq!(home.import(raw), [3, 0, 0, 0]);
    let blue = home.one("Blue");
    assert_eq!(blue["title"], "Blue, \"Grey\"");
    assert_eq!(blue["score"], "80/100");
    assert_eq!(blue["ended"], "2024-02-29");
    assert_eq!(blue["links"], json!(["goodreads:10"]));
    assert_eq!(blue["kind"], "book");
    assert_eq!(home.one("Grove")["state"], "want");
    assert_eq!(home.one("Harbour")["state"], "reading");
    assert_eq!(home.import(raw), [0, 0, 3, 0]);
}

#[test]
fn a_watchlist_is_not_a_diary() {
    let home = Home::new("letterboxd");
    let list = b"Date,Name,Year,Letterboxd URI\n2022-01-01,Seaside,2008,https://boxd.it/7x";
    let watch = home.file("watchlist.csv", list);
    let answer = home.ask("import", json!({"file":watch})).unwrap();
    assert_eq!(answer["from"], "Letterboxd");
    let one = home.one("Seaside");
    assert_eq!(one["state"], "want");
    assert!(one["ended"].is_null());
    let diary = b"Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date\n2022-01-03,Sea Side,2008,https://boxd.it/7x,4.5,,,2022-01-02";
    assert_eq!(home.import(diary), [0, 1, 0, 0]);
    let one = home.one("Seaside");
    assert_eq!(one["state"], "finished");
    assert_eq!(one["kind"], "film");
    assert_eq!(one["ended"], "2022-01-02");
    assert_eq!(one["score"], "90/100");
    assert_eq!(one["links"], json!(["letterboxd:7x"]));
}

#[test]
fn choose_columns_before_a_dry_run() {
    let home = Home::new("csv");
    let file = home.file("mine.csv", b"Series name,Last read,Score,Status,Kind\nLantern,4.5,77,paused,manga\nMissing,2\n,3,99,want,comic\nFog,?,104,reading,comic\n");
    let headings = home.ask("import", json!({"file":file,"headings":true})).unwrap();
    assert_eq!(headings["fields"]["state"], "Status");
    assert_eq!(headings["headers"][0], "Series name");
    let columns = r#"{"title":"Series name","upto":"Last read","state":""}"#;
    let trial = home.ask("import", json!({"file":file,"columns":columns,"try":true})).unwrap();
    assert_eq!(trial["new"], 2);
    assert_eq!(trial["left"], 2);
    assert_eq!(trial["parts"], 1);
    assert!(home.ask("import", json!({"file":file,"columns":r#"{"title":"Missing"}"#})).is_err());
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0);
    home.ask("import", json!({"file":file,"columns":columns})).unwrap();
    let one = home.one("Lantern");
    assert_eq!(one["score"], "77/100");
    assert_eq!(one["kind"], "comic");
    assert!(one["state"].is_null());
    assert_eq!(one["upto"], "4.5");
}

#[test]
fn unbounded_or_broken_csv_never_commits_a_prefix() {
    let home = Home::new("bad-csv");
    for rest in ["\"two,4".to_owned(), "x\"y,3".into(), ",".repeat(80), "x".repeat((1 << 20) + 1)] {
        let file = home.file("bad.csv", format!("title,score\nOne,7\n{rest}").as_bytes());
        assert!(home.ask("import", json!({"file":file})).is_err());
    }
    assert_eq!(home.ask("remembered", json!({})).unwrap()["all"], 0);
}

#[test]
fn viewing_dates_and_rating_dates_have_different_meanings() {
    let home = Home::new("watched");
    let watched = home.file("watched.csv", b"Date,Name,Year,Letterboxd URI\n2020-02-29,Rain,2004,https://boxd.it/7");
    let ratings =
        home.file("ratings.csv", b"Date,Name,Year,Letterboxd URI,Rating\n2021-03-15,Hail,2010,https://boxd.it/8,3.5");
    home.ask("import", json!({"file":watched})).unwrap();
    home.ask("import", json!({"file":ratings})).unwrap();
    assert_eq!(home.one("Rain")["ended"], "2020-02-29");
    let hail = home.one("Hail");
    assert!(hail["ended"].is_null());
    assert_eq!(hail["score"], "70/100");
}
