//! A publisher only ever changes files, and everybody who has the old one can tell what became of it.
use super::super::tests::{Temp, holds, stamp};
use super::*;
use ferry_core::SecretKey;
use std::path::{Path, PathBuf};

struct Desk {
    _t: Temp,
    home: PathBuf,
    shelf: Shelf,
    key: SecretKey,
}
impl Desk {
    fn new() -> Desk {
        let t = Temp::new();
        let home = t.0.join("home");
        let shelf = Shelf::open(&home, Path::new("/comics")).unwrap();
        Desk { shelf, home, key: SecretKey::from_bytes([[1; 32]; 2]), _t: t }
    }
    fn put(&self, name: &str, pages: &[u32]) {
        let turn = pages.iter().fold(7, |all, n| all * 31 + i64::from(*n));
        let change = self.shelf.begin().unwrap();
        self.shelf.save(Path::new(&format!("/comics/{name}.cbz")), stamp(turn), &holds(pages)).unwrap();
        change.commit().unwrap();
    }
    fn gone(&self, name: &str) {
        self.shelf.forget(Path::new(&format!("/comics/{name}.cbz"))).unwrap();
    }
    fn sign(&self) {
        crate::sign::publish(&self.shelf, &self.key, "Mine").unwrap();
    }
    fn is(&self, name: &str) -> (Print, Release) {
        let place = format!("{name}.cbz").into_bytes();
        let work = self.shelf.db.one(&format!("{WORK} where place = ?"), [place], Work::read).unwrap().unwrap();
        (work.release.unwrap(), self.shelf.signed(work.id).unwrap().unwrap())
    }
    /// Puts it there, signs it, and says what was signed.
    fn now(&self, name: &str, pages: &[u32]) -> (Print, Release) {
        self.put(name, pages);
        self.sign();
        self.is(name)
    }
    /// Everything but `yours.db` can be lost at any time.
    fn lose_the_index(self) -> Desk {
        let Desk { _t, home, shelf, key } = self;
        drop(shelf);
        for file in std::fs::read_dir(&home).unwrap().map(|f| f.unwrap().path()) {
            if !file.file_name().unwrap().to_string_lossy().starts_with("yours.db") {
                let _ = std::fs::remove_file(&file).or_else(|_| std::fs::remove_dir_all(&file));
            }
        }
        Desk { shelf: Shelf::open(&home, Path::new("/comics")).unwrap(), home, key, _t }
    }
}
fn says(release: &Release) -> (u64, Option<Print>) {
    (release.number, release.replaces)
}

#[test]
fn changing_a_file_you_signed_says_what_its_a_fix_of() {
    let desk = Desk::new();
    let (first, one) = desk.now("Low Tide/One", &[1, 2, 3]);
    assert_eq!(says(&one), (1, None));
    let (second, two) = desk.now("Low Tide/One", &[1, 2, 4]);
    assert_eq!(says(&two), (2, Some(first)));
    let (_, three) = desk.now("Low Tide/One", &[1, 2, 5]);
    assert_eq!(says(&three), (3, Some(first)), "every later one names the first, so nobody needs the ones between");
    assert_ne!(second, first);
    // Without a chapter number, "v2" is the second volume and not a second try.
    assert_eq!(says(&desk.now("Low Tide/One v2", &[1, 2, 6]).1), (1, None));
    // Something else entirely is a chapter of its own.
    assert_eq!(says(&desk.now("Low Tide/Two", &[7, 8]).1), (1, None));
}
#[test]
fn looking_again_makes_no_new_version() {
    let desk = Desk::new();
    desk.now("Low Tide/One", &[1, 2, 3]);
    let fixed = desk.now("Low Tide/One", &[1, 2, 4]);
    desk.shelf.save(Path::new("/comics/Low Tide/One.cbz"), stamp(99), &holds(&[1, 2, 4])).unwrap();
    desk.sign();
    assert_eq!(desk.is("Low Tide/One").0, fixed.0);
    let desk = desk.lose_the_index();
    assert_eq!(desk.now("Low Tide/One", &[1, 2, 4]).0, fixed.0, "the index was lost, and it became another release");
    assert_eq!(desk.now("Low Tide/One", &[1, 2, 5]).1.number, 3, "and the one after that starts again");
}
#[test]
fn a_second_try_is_a_fix_of_the_first() {
    let desk = Desk::new();
    let (first, _) = desk.now("Low Tide/Chapter 1", &[1, 2, 3]);
    assert_eq!(says(&desk.now("Low Tide/Chapter 1v2", &[1, 2, 4]).1), (2, Some(first)));
    assert_eq!(says(&desk.now("Low Tide/Chapter 1v3", &[1, 2, 5]).1), (3, Some(first)));
    assert_eq!(desk.is("Low Tide/Chapter 1").0, first, "the first one was signed again");
    // Somebody else's try isn't.
    assert_eq!(says(&desk.now("Low Tide/Chapter 1v4 [Ann]", &[1, 2, 6]).1), (1, None));
    // All at once comes to the same.
    let other = Desk::new();
    for (name, pages) in [("1v3", [1, 2, 5]), ("1", [1, 2, 3]), ("1v2", [1, 2, 4])] {
        other.put(&format!("Low Tide/Chapter {name}"), &pages);
    }
    other.sign();
    for name in ["Low Tide/Chapter 1", "Low Tide/Chapter 1v2", "Low Tide/Chapter 1v3"] {
        assert_eq!(other.is(name).0, desk.is(name).0, "{name}");
    }
}
#[test]
fn a_second_try_in_place_of_the_first_is_a_fix_too() {
    let desk = Desk::new();
    let (first, _) = desk.now("Low Tide/Chapter 1", &[1, 2, 3]);
    desk.gone("Low Tide/Chapter 1");
    assert_eq!(says(&desk.now("Low Tide/Chapter 1v2", &[1, 2, 4]).1), (2, Some(first)));
}
#[test]
fn a_changed_name_is_a_fix() {
    let desk = Desk::new();
    let (first, _) = desk.now("Low Tide/Chaptre 1", &[1, 2, 3]);
    desk.gone("Low Tide/Chaptre 1");
    let (_, named) = desk.now("Low Tide/Chapter 1", &[1, 2, 3]);
    assert_eq!((says(&named), named.title.as_str()), ((2, Some(first)), "Chapter 1"));
}
/// The new name is written down before the old one is forgotten.
#[test]
fn a_changed_name_is_a_fix_even_if_an_app_was_looking() {
    let desk = Desk::new();
    let (first, _) = desk.now("Low Tide/Chaptre 1", &[1, 2, 3]);
    desk.shelf.db.run("update series set private = 1", []).unwrap();
    desk.shelf.set("known", "1").unwrap();
    desk.put("Low Tide/Chapter 1", &[1, 2, 3]);
    crate::sign::early(&desk.shelf, &desk.key, &[Path::new("/comics/Low Tide/Chapter 1.cbz")]).unwrap();
    desk.gone("Low Tide/Chaptre 1");
    desk.sign();
    assert_eq!(says(&desk.is("Low Tide/Chapter 1").1), (2, Some(first)));
}
#[test]
fn touching_an_old_try_leaves_the_later_one_newest() {
    let desk = Desk::new();
    let (first, _) = desk.now("Low Tide/Chapter 1", &[1, 2, 3]);
    let (_, later) = desk.now("Low Tide/Chapter 1v2", &[1, 2, 4]);
    let (print, old) = desk.now("Low Tide/Chapter 1", &[1, 9, 3]);
    assert!(line(&old, print).1 < line(&later, desk.is("Low Tide/Chapter 1v2").0).1, "the old try became the newest");
    assert_eq!(later.replaces, Some(first));
}
#[test]
fn a_note_is_only_on_what_was_fixed() {
    let desk = Desk::new();
    let home = desk.home.clone();
    let noted = |note: &str| crate::sign::noted(&desk.shelf, &home, Some(note)).unwrap();
    desk.put("Low Tide/One", &[1, 2, 3]);
    assert_eq!(noted("Fixed a typo"), 0, "a first version has nothing to fix");
    assert_eq!(desk.is("Low Tide/One").1.note, None);
    desk.put("Low Tide/One", &[1, 2, 4]);
    desk.put("Low Tide/Two", &[5, 6]);
    assert_eq!(noted("  Fixed a typo on page 3 "), 1);
    assert_eq!(desk.is("Low Tide/One").1.note.as_deref(), Some("Fixed a typo on page 3"));
    assert_eq!(desk.is("Low Tide/Two").1.note, None);
    desk.put("Low Tide/One", &[1, 2, 7]);
    noted(&"é".repeat(900));
    assert_eq!(desk.is("Low Tide/One").1.note.unwrap().chars().count(), LONG);
}
#[test]
fn a_new_key_that_isnt_you_starts_again() {
    let mut desk = Desk::new();
    desk.now("Low Tide/One", &[1, 2, 3]);
    desk.key = SecretKey::from_bytes([[2; 32]; 2]);
    assert_eq!(says(&desk.now("Low Tide/One", &[1, 2, 4]).1), (1, None), "a claim nobody would believe");
}
#[test]
fn a_fix_in_a_private_series_stays_private() {
    let desk = Desk::new();
    desk.now("Shy/1", &[1, 2, 3]);
    desk.shelf.keep_private(&desk.shelf.series_at(b"Shy/").unwrap().unwrap(), true).unwrap();
    desk.sign();
    for name in ["Shy/1", "Shy/1v2"] {
        let (print, fixed) = desk.now(name, &[1, 2, 4 + name.len() as u32]);
        assert!(fixed.replaces.is_some());
        assert!(!desk.shelf.shows(&print).unwrap(), "{name} was shown to somebody you invited");
    }
}
