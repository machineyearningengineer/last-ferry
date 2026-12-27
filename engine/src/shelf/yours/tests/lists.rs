//! Reading lists and bookmarks must survive filtering and offline ties.
use super::*;
use crate::{action::Asked, actions::find, answers::hex};
use serde_json::{Value, json};
use std::fs;

struct Books(Temp, Shelf);
impl Books {
    fn new(files: &[(&str, &[u32])]) -> Self {
        let t = Temp::new();
        let root = t.0.join("books");
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let shelf = Shelf::open(&t.0.join("index"), &root).unwrap();
        for (path, pages) in files {
            shelf.save(&root.join(path), stamp(1), &holds(pages)).unwrap();
        }
        crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
        Self(t, shelf)
    }
    fn ask(&self, name: &str, args: Value) -> R<Value> {
        let asked = Asked {
            folder: &self.1.root,
            home: &self.0.0.join("index"),
            told: args.as_object().unwrap(),
            say: &|_| {},
        };
        Ok(find(name).unwrap().run(&asked)?.data)
    }
}

#[test]
fn the_limit_counts_only_series_you_can_resume() {
    let Books(_t, shelf) = Books::new(&[("A/1.cbz", &[1, 2]), ("B/1.cbz", &[3])]);
    let works = shelf.works(&[], 2).unwrap();
    shelf.read_to(&works[0], 1, false).unwrap();
    shelf.read_to(&works[1], 1, false).unwrap();
    let carry = shelf.reading(1).unwrap();
    assert_eq!(carry.len(), 1);
    assert_eq!(carry[0].0.title, "A");
}

#[test]
fn removing_the_only_open_work_returns_the_series_to_new() {
    let Books(_t, shelf) = Books::new(&[("A/1.cbz", &[1, 2]), ("A/2.cbz", &[3])]);
    shelf.read_to(&shelf.works(&[], 1).unwrap()[0], 1, false).unwrap();
    let stage = || shelf.db.one("select stage from series where id = 1", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(stage(), Some(1));
    shelf.forget(&shelf.root.join("A/1.cbz")).unwrap();
    assert_eq!(stage(), Some(0));
}

#[test]
fn the_first_chapter_with_a_summary_supplies_the_description() {
    let Books(_t, shelf) = Books::new(&[("A/1.cbz", &[1]), ("A/2.cbz", &[2])]);
    let mut second = holds(&[2]);
    second.about.as_mut().unwrap().blurb = "Night crossing".into();
    shelf.save(&shelf.root.join("A/2.cbz"), stamp(2), &second).unwrap();
    assert_eq!(shelf.series(&[], 1).unwrap()[0].blurb, "Night crossing");
}

#[test]
fn two_series_sharing_a_first_chapter_cannot_overwrite_each_other_in_a_pile() {
    let books = Books::new(&[("A/1.cbz", &[1]), ("A/2.cbz", &[2]), ("B/1.cbz", &[1]), ("B/2.cbz", &[3])]);
    let before = books.1.facts().unwrap();
    let err = books.ask("pile", json!({"series":hex(b"A/"),"with":hex(b"B/")})).unwrap_err();
    assert!(err.to_string().contains("first chapter"), "{err}");
    assert_eq!(books.1.facts().unwrap(), before);
}

#[test]
fn bookmarks_at_the_same_millisecond_page_through_once_even_with_missing_books() {
    let books = Books::new(&[("A/1.cbz", &[1, 2]), ("B/1.cbz", &[3])]);
    let works = books.1.works(&[], 2).unwrap();
    let mark = |about: Vec<u8>, spot| Fact { about, what: "mark".into(), spot, value: "1".into(), at: 1234 };
    books
        .1
        .hear(&[
            mark(vec![255; 32], 1),
            mark(works[0].same.clone().unwrap(), 1),
            mark(works[0].same.clone().unwrap(), 2),
            mark(works[1].same.clone().unwrap(), 1),
        ])
        .unwrap();
    let mut args = json!({"most":1});
    let mut got = vec![];
    for _ in 0..4 {
        let page = books.ask("marks", args.clone()).unwrap();
        let Some(row) = page["marks"].as_array().unwrap().first() else { break };
        got.push((row["series"].as_str().unwrap().to_string(), row["page"].as_u64().unwrap()));
        args["before"] = page["next"].clone();
    }
    got.sort();
    assert_eq!(got, [("A".into(), 1), ("A".into(), 2), ("B".into(), 1)]);
    for before in [json!(1234), json!("1234")] {
        assert_eq!(books.ask("marks", json!({"before":before})).unwrap()["marks"], json!([]));
    }
    assert!(books.ask("marks", json!({"before":"broken"})).is_err());
}

#[test]
fn a_full_batch_of_completed_series_does_not_hide_an_older_read() {
    let Books(_t, shelf) = Books::new(&[("A/1.cbz", &[1, 2])]);
    shelf.read_to(&shelf.works(&[], 1).unwrap()[0], 1, false).unwrap();
    for i in 3..22 {
        shelf.save(&shelf.root.join(format!("B{i}/1.cbz")), stamp(i.into()), &holds(&[i])).unwrap();
    }
    crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    for book in shelf.works(&[], 30).unwrap().into_iter().skip(1) {
        shelf.read_to(&book, 1, false).unwrap();
    }
    // Even when all finished books tie, the next batch starts strictly after the last candidate.
    shelf.db.run("update work set seen = 8000000000000 where done = 1", []).unwrap();
    assert_eq!(shelf.reading(1).unwrap()[0].0.title, "A");
}
