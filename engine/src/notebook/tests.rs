//! What's in the files, going by what a person kept.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;
use crate::entry::tests::Home;
use serde_json::Value;
use std::fs;

struct Kept {
    home: Home,
    to: std::path::PathBuf,
}
impl Kept {
    fn new(name: &str) -> Kept {
        let home = Home::new(name);
        let to = home.0.join("out");
        fs::create_dir(&to).unwrap();
        for n in 1..=2 {
            home.put(&format!("Low Tide/Low Tide {n}.cbz"), n);
        }
        home.ask("look", json!({})).unwrap();
        Kept { home, to }
    }
    fn release(&self, label: &str) -> String {
        let all = self.home.ask("shelf", json!({})).unwrap();
        let one = all["works"].as_array().unwrap().iter().find(|w| w["label"] == label).unwrap();
        one["release"].as_str().unwrap().into()
    }
    fn write(&self) -> Value {
        self.home.ask("notebook", json!({ "to": self.to })).unwrap()
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.to.join(name)).unwrap()
    }
}

#[test]
fn everything_you_kept_is_in_one_file_for_each_series() {
    let kept = Kept::new("notebook");
    assert_eq!(kept.write()["files"], json!([]));
    let (one, two) = (kept.release("Chapter 1"), kept.release("Chapter 2"));
    kept.home.ask("mark", json!({ "release": two, "whole": true })).unwrap();
    kept.home.ask("mark", json!({ "release": one, "page": 1 })).unwrap();
    let light =
        json!({ "release": one, "page": 1, "quote": "the <img> tide", "boxes": "1 2 3 4", "note": "Yes *this*" });
    kept.home.ask("note", light).unwrap();
    assert_eq!(kept.write()["files"], json!(["Low Tide.md"]));
    let text = kept.read("Low Tide.md");
    let body = text.split_once("\n---\n\n").unwrap().1;
    let link = |release: &str| {
        let home = kept.home.ask("pages", json!({ "release": release, "portable": true })).unwrap();
        (home["portable"].as_str().unwrap().to_string(), home["pages"][0]["portable"].as_str().unwrap().to_string())
    };
    let ((first, page), (second, _)) = (link(&one), link(&two));
    assert_eq!(
        body,
        format!(
            "# Low Tide\n\n## [Chapter 1]({first})\n\n### [Page 1]({page})\n\nStarred.\n\n> the \\<img\\> tide\n\nYes *this*\n\n\
             ## [Chapter 2]({second})\n\nStarred.\n"
        )
    );
    assert!(text.starts_with("---\nferry: 1 ") && text.contains("\ntitle: \"Low Tide\"\n---\n"));
    // Nothing changed, so nothing is written.
    assert_eq!(kept.write()["written"], json!(0));
}

#[test]
fn what_you_kept_in_a_chapter_that_went_stays_in_the_file() {
    let kept = Kept::new("notebook-gone");
    let one = kept.release("Chapter 1");
    kept.home.ask("note", json!({ "release": one, "page": 1, "note": "Don't lose this" })).unwrap();
    kept.home.ask("mark", json!({ "release": kept.release("Chapter 2"), "page": 1 })).unwrap();
    kept.write();
    fs::remove_file(kept.home.0.join("comics/Low Tide/Low Tide 1.cbz")).unwrap();
    kept.home.ask("look", json!({})).unwrap();
    assert_eq!(kept.write()["files"], json!(["Low Tide.md"]));
    let text = kept.read("Low Tide.md");
    let (there, gone) =
        (text.find("Chapter 2").unwrap(), text.find("## Chapter 1\n\n### Page 1\n\nDon't lose this").unwrap());
    assert!(there < gone);
}

#[test]
fn a_drawing_is_a_picture_beside_the_words_and_goes_when_its_taken_back() {
    let kept = Kept::new("notebook-drawing");
    let one = kept.release("Chapter 1");
    let draw = |line: &str| {
        let told = json!({ "release": one, "page": 1, "line": line, "pen": 100 });
        kept.home.ask("note", told).unwrap()["id"].clone()
    };
    let ids = [draw("0 0 5000 10000"), draw("2500 2500")];
    let all = kept.write();
    assert_eq!(all["drawings"], json!(["Low Tide, Chapter 1, page 1.svg"]));
    let picture = kept.read("Drawings/Low Tide, Chapter 1, page 1.svg");
    let parsed = roxmltree::Document::parse(&picture).unwrap();
    assert_eq!(parsed.root_element().attribute("viewBox"), Some("0 0 800 1200"));
    let paths: Vec<_> = parsed.descendants().filter_map(|n| n.attribute("d")).collect();
    assert_eq!(paths, ["M0.0 0.0 L400.0 1200.0", "M200.0 300.0 h0.01"]);
    assert!(
        kept.read("Low Tide.md").contains("![Drawing on page 1](Drawings/Low%20Tide,%20Chapter%201,%20page%201.svg)")
    );
    assert_eq!(kept.write()["written"], json!(0));
    // Somebody else's file in there stays, and so does the folder.
    fs::write(kept.to.join("Drawings/mine.svg"), "<svg/>").unwrap();
    for id in ids {
        kept.home.ask("note", json!({ "release": one, "id": id, "off": true })).unwrap();
    }
    assert_eq!(kept.write()["removed"], json!(2));
    let left: Vec<_> = fs::read_dir(kept.to.join("Drawings")).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(left, ["mine.svg"]);
}

#[test]
fn drawings_never_go_through_a_link_to_another_folder() {
    let kept = Kept::new("notebook-link");
    let away = kept.home.0.join("away");
    fs::create_dir(&away).unwrap();
    std::os::unix::fs::symlink(&away, kept.to.join("Drawings")).unwrap();
    let told = json!({ "release": kept.release("Chapter 1"), "page": 1, "line": "1 2 3 4" });
    kept.home.ask("note", told).unwrap();
    assert!(kept.home.ask("notebook", json!({ "to": kept.to })).is_err());
    assert_eq!(fs::read_dir(away).unwrap().count(), 0);
}

#[test]
fn a_chapter_that_was_never_named_is_still_written() {
    let kept = Kept::new("notebook-unnamed");
    kept.home.ask("note", json!({ "release": kept.release("Chapter 1"), "page": 1, "note": "Still here" })).unwrap();
    fs::remove_file(kept.home.0.join("comics/Low Tide/Low Tide 1.cbz")).unwrap();
    kept.home.ask("look", json!({})).unwrap();
    assert_eq!(kept.write()["files"], json!(["No longer on your shelf.md"]));
    assert!(kept.read("No longer on your shelf.md").contains("Still here"));
}

#[test]
fn it_only_writes_where_a_person_said_and_never_among_the_comics() {
    let kept = Kept::new("notebook-where");
    for to in [
        kept.home.0.join("comics"),
        kept.home.0.join("comics/Low Tide"),
        kept.home.0.join("home"),
        kept.home.0.join("none"),
    ] {
        assert!(kept.home.ask("notebook", json!({ "to": to })).is_err());
    }
    assert!(crate::action::for_agent("notebook").is_err());
}

#[test]
fn words_somebody_else_wrote_are_only_words() {
    for (told, plain) in [
        ("# Not\na heading", "\\# Not a heading"),
        ("- not a list", "\\- not a list"),
        ("12. not a list", "12\\. not a list"),
        ("No. 5", "No. 5"),
        ("![x](http://x)", "\\!\\[x\\](http://x)"),
        ("[[x]] $y$ %%z%%", "\\[\\[x\\]\\] \\$y\\$ \\%\\%z\\%\\%"),
    ] {
        assert_eq!(page::plain(told), plain);
    }
}
