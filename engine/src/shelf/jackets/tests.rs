//! What has to be true of a cover that sits beside the chapters.
use crate::{
    entry::tests::Home,
    shelf::{Shelf, Way},
};
use ferry_core::Print;
use serde_json::{Value, json};
use std::fs;

fn bytes(n: u8) -> Vec<u8> {
    [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[n; 99]].concat()
}
fn picture(home: &Home, name: &str, n: u8) -> String {
    let at = home.0.join("comics").join(name);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, bytes(n)).unwrap();
    Print::of(&bytes(n)).to_string()
}
fn all(home: &Home) -> Vec<Value> {
    home.series();
    home.ask("series", json!({})).unwrap()["series"].as_array().unwrap().clone()
}
/// Its only series: the cover, how many chapters it has, and what they're called.
fn one(home: &Home) -> (String, u64, Vec<String>) {
    let all = all(home);
    assert_eq!(all.len(), 1, "{all:?}");
    let works = home.ask("shelf", json!({ "series": all[0]["id"] })).unwrap()["works"].clone();
    let names = works.as_array().unwrap().iter().map(|w| w["label"].as_str().unwrap().to_string()).collect();
    (all[0]["cover"].as_str().unwrap().into(), all[0]["chapters"].as_u64().unwrap(), names)
}
fn chapters(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_cover_beside_chapters_is_the_cover_of_the_series() {
    let home = Home::new("jacket");
    home.put("Series/Chapter 001.cbz", 1);
    home.put("Series/Chapter 002.cbz", 2);
    let cover = picture(&home, "Series/Cover.webp", 9);
    let want = (cover.clone(), 2, chapters(&["Chapter 1", "Chapter 2"]));
    assert_eq!(one(&home), want);
    // Reading every file again changes nothing, and neither does a new chapter.
    home.ask("look", json!({ "again": true })).unwrap();
    assert_eq!(one(&home), want);
    home.put("Series/Chapter 003.cbz", 3);
    assert_eq!(one(&home), (cover, 3, chapters(&["Chapter 1", "Chapter 2", "Chapter 3"])));
    let total = home.ask("shelf", json!({})).unwrap();
    assert_eq!(total["works"].as_array().unwrap().len(), 3);
    // Another picture there takes its place. Without one, it's the first page again.
    let next = picture(&home, "Series/Cover.webp", 10);
    assert_eq!(one(&home).0, next);
    fs::remove_file(home.0.join("comics/Series/Cover.webp")).unwrap();
    assert_eq!((one(&home).0, one(&home).1), (Print::of(&bytes(1)).to_string(), 3));
}

#[test]
fn a_cover_can_come_before_its_chapters_and_sit_beside_folders() {
    let home = Home::new("jacket-first");
    let cover = picture(&home, "Series/folder.jpg", 9);
    assert_eq!(one(&home).1, 1, "a folder with only a picture in it is still a chapter");
    home.put("Series/Chapter 1.cbz", 1);
    assert_eq!(one(&home), (cover.clone(), 1, chapters(&["Chapter 1"])));
    fs::remove_file(home.0.join("comics/Series/Chapter 1.cbz")).unwrap();
    // Chapters that are folders of pictures, each with a cover of its own that's a page.
    for n in 1..=2u8 {
        picture(&home, &format!("Series/Chapter {n}/cover.png"), n * 20);
        picture(&home, &format!("Series/Chapter {n}/01.png"), n * 20 + 1);
    }
    assert_eq!(one(&home), (cover, 2, chapters(&["Chapter 1", "Chapter 2"])));
    let works = home.ask("shelf", json!({})).unwrap()["works"].clone();
    assert!(works.as_array().unwrap().iter().all(|w| w["pages"] == 2), "a cover inside a chapter is a page: {works}");
}

#[test]
fn a_cover_further_in_and_one_for_a_volume_arent_chapters() {
    let home = Home::new("jacket-deep");
    home.put("Shelf/Series/Volume 1/Chapter 1.cbz", 1);
    home.put("Shelf/Series/Volume 2/Chapter 2.cbz", 2);
    picture(&home, "Shelf/Series/Volume 1/cover.jpg", 8);
    let cover = picture(&home, "Shelf/Series/cover.jpg", 9);
    let (is, count, _) = one(&home);
    assert_eq!((is, count), (cover, 2));
}

#[test]
fn a_picture_that_isnt_called_a_cover_is_still_a_chapter() {
    let home = Home::new("jacket-not");
    home.put("Series/Chapter 1.cbz", 1);
    picture(&home, "Series/cover.png", 9);
    assert_eq!(one(&home).1, 1);
    // With a page beside it, it's a chapter of loose pictures, and the cover is in it.
    picture(&home, "Series/01.png", 10);
    all(&home);
    let (_, count, _) = one(&home);
    let works = home.ask("shelf", json!({})).unwrap()["works"].clone();
    let pages: Vec<u64> = works.as_array().unwrap().iter().map(|w| w["pages"].as_u64().unwrap()).collect();
    assert_eq!((count, pages.iter().sum::<u64>()), (2, 3));
}

/// A shelf from before this has the cover as a chapter, signed and maybe read. Its index is kept.
#[test]
fn an_older_shelf_loses_the_extra_chapter_and_keeps_every_place() {
    let home = Home::new("jacket-old");
    // It sorted first, so what you chose for the series was written on it.
    home.put("Alpha/zine one.cbz", 1);
    let cover = picture(&home, "Alpha/cover.png", 9);
    home.put("Beta/Chapter 1.cbz", 2);
    home.series();
    let open = || Shelf::open(&home.0.join("home"), &home.0.join("comics").canonicalize().unwrap()).unwrap();
    let shelf = open();
    let file: i64 = shelf.db.one("select file from jacket", [], |r| r.get(0)).unwrap().unwrap();
    // Put it back as it was.
    shelf.db.run("delete from jacket where file = ?", [file]).unwrap();
    let read = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?));
    let (part, _) = shelf.db.one("select id, place from series where title = 'Alpha'", [], read).unwrap().unwrap();
    let same = crate::shelf::same([Print::read(&cover).unwrap()]);
    shelf
        .db
        .run(
            "insert into work(place, spot, part, title, same, pages) values(x'416c7068612f', x'00', ?, 'Alpha', ?, 1)",
            rusqlite::params![part, same.as_bytes()],
        )
        .unwrap();
    let work = shelf.db.last_id();
    shelf.db.run("update page set work = ? where file = ?", [work, file]).unwrap();
    shelf.db.run("update file set work = ? where id = ?", [work, file]).unwrap();
    shelf.db.run("insert into chapter(part, spot, missing) values(?, x'00', 0)", [part]).unwrap();
    shelf.db.run("update work set chapter = ? where id = ?", [shelf.db.last_id(), work]).unwrap();
    let zine = shelf.works(&[], 9).unwrap().into_iter().find(|w| w.title == "zine one").unwrap();
    shelf.read_to(&zine, 1, false).unwrap();
    let series = shelf.series_at(b"Alpha/").unwrap().unwrap();
    assert_eq!(series.chapters, 2);
    shelf.turn(&series, Some(Way::Rtl)).unwrap();
    let index = shelf.db.at.clone();
    drop(shelf);
    rusqlite::Connection::open(index).unwrap().execute("drop table jacket", []).unwrap();

    let was = fs::read_dir(home.0.join("home")).unwrap().count();
    let after = all(&home);
    assert_eq!(fs::read_dir(home.0.join("home")).unwrap().count(), was, "the index was built again");
    let alpha = after.iter().find(|s| s["title"] == "Alpha").unwrap();
    assert_eq!((&alpha["chapters"], &alpha["cover"], &alpha["read"]), (&json!(1), &json!(cover), &json!(1)));
    let shelf = open();
    let series = shelf.series_at(b"Alpha/").unwrap().unwrap();
    assert_eq!(shelf.way(&series).unwrap(), Some(Way::Rtl));
    let zine = shelf.works(&[], 9).unwrap().into_iter().find(|w| w.title == "zine one").unwrap();
    assert!(zine.at.done && zine.at.page == Some(1));
}
