//! Your place follows the story, never the file, and nothing you did yourself is ever undone by a list.
use super::super::hidden::tests::Here;
use super::*;
use crate::{about, shelf::At};

const A: Id = [1; 16];

/// A series of numbered chapters. Its pages start from `seed`, so another one is another edition.
fn files(place: &str, seed: u32, chapters: std::ops::RangeInclusive<u32>) -> Vec<(String, Vec<u32>)> {
    chapters.map(|n| (format!("{place}/Chapter {n}.cbz"), vec![seed + n * 2, seed + n * 2 + 1])).collect()
}
fn here(all: &[Vec<(String, Vec<u32>)>]) -> Here {
    let all = all.concat();
    Here::new(&all.iter().map(|(path, pages)| (path.as_str(), &pages[..])).collect::<Vec<_>>())
}
impl Here {
    /// What a list says, as long ago as a list says it.
    fn listed(&self, id: &Id, upto: &str) {
        let far = i64::from(chapter::written_number(upto).unwrap());
        let all = [("entry", "comic", 1), ("title", "Tide", 1), ("state", "reading", 1), ("upto", upto, 1 + far)];
        for (what, value, at) in all {
            self.shelf.note(id, [(what, 0, value.into())], at).unwrap();
        }
    }
    fn link(&self, place: &str, id: &Id) {
        self.shelf.join(&self.at(place), id, self.shelf.tick().unwrap()).unwrap();
        self.shelf.carry_on([*id]).unwrap();
    }
    fn unlink(&self, place: &str, id: &Id) {
        self.shelf.part(&self.at(place), &[*id], self.shelf.tick().unwrap()).unwrap();
        self.shelf.carry_place(self.at(place).id, true).unwrap();
    }
    fn next(&self, place: &str) -> Option<String> {
        self.shelf.now_in(&self.at(place)).unwrap().map(|work| work.label)
    }
    fn chapter(&self, place: &str, n: u32) -> Work {
        let all = self.shelf.chapters_in(&self.at(place).place, &[], 999).unwrap();
        all.into_iter().map(|c| c.work).find(|w| w.label == format!("Chapter {n}")).unwrap()
    }
    fn reads(&self, place: &str, n: u32) -> At {
        self.shelf.read_to(&self.chapter(place, n), 2, false).unwrap()
    }
    fn upto(&self, id: &Id) -> Option<String> {
        self.shelf.said_of(id, "upto").unwrap()
    }
}
fn next(n: u32) -> Option<String> {
    Some(format!("Chapter {n}"))
}

#[test]
fn a_linked_series_starts_where_you_left_off_and_unlinking_puts_it_back() {
    let here = here(&[files("Tide", 0, 1..=9)]);
    here.listed(&A, "6");
    assert_eq!((here.at("Tide").done, here.next("Tide")), (0, None));
    here.link("Tide", &A);
    assert_eq!((here.at("Tide").done, here.next("Tide")), (6, next(7)));
    // It doesn't say that you opened any of them.
    assert!(here.shelf.begun().unwrap().is_empty());
    here.unlink("Tide", &A);
    assert_eq!((here.at("Tide").done, here.next("Tide")), (0, None));
    here.link("Tide", &A);
    assert_eq!((here.at("Tide").done, here.next("Tide")), (6, next(7)));
}

#[test]
fn what_you_read_yourself_stays_and_moves_the_title_on() {
    let here = here(&[files("Tide", 0, 1..=9)]);
    here.reads("Tide", 1);
    here.listed(&A, "5");
    here.link("Tide", &A);
    // You were at 2 here, and the list is further.
    assert_eq!(here.next("Tide"), next(6));
    here.reads("Tide", 6);
    assert_eq!((here.upto(&A), here.next("Tide")), (Some("6".into()), next(7)));
    // A look at the last one doesn't finish what's in between.
    here.reads("Tide", 9);
    assert_eq!(here.upto(&A), Some("6".into()));
    here.unlink("Tide", &A);
    assert_eq!(here.at("Tide").done, 3);
}

#[test]
fn going_through_it_again_goes_to_the_very_next_one() {
    let here = here(&[files("Tide", 0, 1..=9)]);
    here.listed(&A, "6");
    here.link("Tide", &A);
    here.reads("Tide", 2);
    assert_eq!(here.next("Tide"), next(3));
}

#[test]
fn a_chapter_you_marked_unread_stays_unread() {
    let here = here(&[files("Tide", 0, 1..=9)]);
    here.listed(&A, "6");
    here.link("Tide", &A);
    here.shelf.unread(&here.chapter("Tide", 4)).unwrap();
    here.shelf.carry_on([A]).unwrap();
    assert!(!here.chapter("Tide", 4).at.done);
    assert_eq!(here.at("Tide").done, 5);
}

#[test]
fn moving_to_another_source_keeps_your_place_and_both_go_on_together() {
    let here = here(&[files("Tide", 0, 1..=9), files("Server Tide", 500, 1..=12)]);
    here.listed(&A, "3");
    here.link("Tide", &A);
    here.reads("Tide", 4);
    here.link("Server Tide", &A);
    assert_eq!(here.next("Server Tide"), next(5));
    here.reads("Server Tide", 5);
    here.reads("Server Tide", 6);
    assert_eq!((here.upto(&A), here.next("Tide")), (Some("6".into()), next(7)));
}

#[test]
fn chapters_that_come_later_are_behind_you_too() {
    let here = here(&[files("Tide", 0, 5..=9)]);
    here.listed(&A, "6");
    here.link("Tide", &A);
    assert_eq!(here.at("Tide").done, 2);
    for (path, pages) in files("Tide", 0, 1..=4) {
        here.put(&path, &pages);
    }
    here.sign();
    here.shelf.settle().unwrap();
    assert_eq!((here.at("Tide").done, here.next("Tide")), (6, next(7)));
}

#[test]
fn numbers_that_start_again_are_never_guessed() {
    let two: Vec<_> = (1..=2)
        .flat_map(|v| {
            (1..=3).map(move |n| (format!("Tide/Vol. {v} Ch. {n}.cbz"), vec![v * 100 + n * 2, v * 100 + n * 2 + 1]))
        })
        .collect();
    let here = here(&[two]);
    here.listed(&A, "2");
    here.link("Tide", &A);
    assert_eq!((here.at("Tide").chapters, here.at("Tide").done), (6, 0));
}

#[test]
fn a_place_you_correct_isnt_brought_back_by_what_it_carried() {
    let here = here(&[files("Tide", 0, 1..=9)]);
    here.listed(&A, "8");
    here.link("Tide", &A);
    here.shelf.note(&A, [("upto", 0, "2".into())], here.shelf.tick().unwrap()).unwrap();
    here.shelf.carry_on([A]).unwrap();
    assert_eq!((here.at("Tide").done, here.upto(&A), here.next("Tide")), (2, Some("2".into()), next(3)));
}

#[test]
fn devices_agree_and_a_link_taken_back_on_one_is_taken_back_on_both() {
    let all = [files("Tide", 0, 1..=9)];
    let (desk, phone) = (here(&all), here(&all));
    desk.listed(&A, "6");
    desk.link("Tide", &A);
    phone.hears(&desk);
    assert_eq!((phone.at("Tide").done, phone.next("Tide")), (6, next(7)));
    phone.reads("Tide", 7);
    desk.hears(&phone);
    assert_eq!((desk.upto(&A), desk.next("Tide")), (Some("7".into()), next(8)));
    desk.unlink("Tide", &A);
    phone.hears(&desk);
    desk.hears(&phone);
    assert_eq!([desk.at("Tide").done, phone.at("Tide").done], [1; 2]);
    assert_eq!(desk.shelf.facts().unwrap().len(), phone.shelf.facts().unwrap().len());
}

#[test]
fn a_tracker_number_in_the_file_finds_its_title_once() {
    let here = here(&[files("Another Name", 0, 1..=9)]);
    let web = "<ComicInfo><Web>https://example.invalid/x https://anilist.co/manga/30013/Tide</Web></ComicInfo>";
    let about = about::read(web.as_bytes());
    assert_eq!(about.links, ["anilist:30013".to_string()].into());
    assert!(!format!("{:?}", about.to_sign()).contains("30013"), "it stays on this device");
    here.shelf.on_sites(here.chapter("Another Name", 1).id, &about.links).unwrap();
    here.listed(&A, "6");
    here.shelf.note(&A, [("link", spot("anilist:1"), "anilist:1".into())], 1).unwrap();
    here.shelf.meet_all().unwrap();
    assert_eq!(here.at("Another Name").done, 0);
    here.shelf.note(&A, [("link", spot("anilist:1"), "anilist:30013".into())], 2).unwrap();
    here.shelf.meet_all().unwrap();
    assert_eq!(here.next("Another Name"), next(7));
    // You know better.
    here.unlink("Another Name", &A);
    here.shelf.meet_all().unwrap();
    assert_eq!(here.at("Another Name").done, 0);
}

#[test]
fn a_book_of_several_stories_is_nobodys() {
    let here = here(&[files("Best Of", 0, 1..=3)]);
    let links = |n: u32| [format!("anilist:{n}")].into();
    here.shelf.on_sites(here.chapter("Best Of", 1).id, &links(1)).unwrap();
    here.shelf.on_sites(here.chapter("Best Of", 2).id, &links(2)).unwrap();
    here.listed(&A, "3");
    here.shelf.note(&A, [("link", spot("anilist:1"), "anilist:1".into())], 1).unwrap();
    here.shelf.meet_all().unwrap();
    assert_eq!(here.at("Best Of").done, 0);
}

#[test]
fn six_hundred_chapters_are_linked_at_once() {
    let here = here(&[files("Long", 0, 1..=600)]);
    here.listed(&A, "550");
    let began = std::time::Instant::now();
    here.link("Long", &A);
    here.reads("Long", 551);
    assert_eq!(here.next("Long"), next(552));
    // Far more than it takes, because the computer may be busy. Looking through all of them for each one would take longer.
    assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
}
