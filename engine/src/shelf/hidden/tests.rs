//! A series you keep private stays private whatever happens to its files, and nothing else becomes private with it.
use super::super::{
    Shelf, named,
    tests::{Temp, holds, stamp},
};
use crate::shelf::yours::Fact;
use ferry_core::{Print, SecretKey};
use std::path::{Path, PathBuf};

mod copied;
mod early;

mod servers;

pub(in crate::shelf) struct Here {
    _t: Temp,
    home: PathBuf,
    pub(in crate::shelf) shelf: Shelf,
}
impl Here {
    pub(in crate::shelf) fn new(files: &[(&str, &[u32])]) -> Here {
        let t = Temp::new();
        let home = t.0.join("home");
        let here = Here { shelf: Shelf::open(&home, Path::new("/comics")).unwrap(), home, _t: t };
        files.iter().for_each(|(path, pages)| here.put(path, pages));
        here.sign();
        here
    }
    pub(in crate::shelf) fn put(&self, path: &str, pages: &[u32]) {
        self.shelf.save(&Path::new("/comics").join(path), stamp(pages[0].into()), &holds(pages)).unwrap();
    }
    pub(in crate::shelf) fn gone(&self, path: &str) {
        self.shelf.forget(&Path::new("/comics").join(path)).unwrap();
    }
    pub(in crate::shelf) fn sign(&self) {
        crate::sign::publish(&self.shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    }
    fn hide(&self, place: &str, yes: bool) {
        self.shelf.keep_private(&self.shelf.series_at(place.as_bytes()).unwrap().unwrap(), yes).unwrap();
        self.sign();
    }
    /// The series people you invited are told about, and the ones they aren't.
    fn seen(&self) -> (Vec<String>, Vec<String>) {
        let sort = |mut all: Vec<String>| {
            all.sort();
            all.dedup();
            all
        };
        let all = self.shelf.items().unwrap().into_iter();
        let (hidden, shown): (Vec<_>, Vec<_>) = all.partition(|one| one.private);
        let names =
            |some: Vec<super::super::Listed>| sort(some.into_iter().filter_map(|one| one.item.series).collect());
        (names(shown), names(hidden))
    }
    fn release(&self, title: &str) -> Print {
        self.shelf.works(&[], 99).unwrap().into_iter().find(|w| w.title == title).unwrap().release.unwrap()
    }
    fn number(&self, all: bool) -> u64 {
        let raw = self.shelf.own(&named(all, "newest")).unwrap().unwrap();
        let at = raw.find("number\\\":").unwrap() + 9;
        raw[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
    }
    /// The same home, with the index thrown away.
    pub(in crate::shelf) fn again(self) -> Here {
        let Here { _t, home, shelf } = self;
        drop(shelf);
        for file in std::fs::read_dir(&home).unwrap().map(|f| f.unwrap().path()) {
            if !file.file_name().unwrap().to_string_lossy().starts_with("yours.db") {
                let _ = std::fs::remove_file(&file).or_else(|_| std::fs::remove_dir_all(&file));
            }
        }
        Here { shelf: Shelf::open(&home, Path::new("/comics")).unwrap(), home, _t }
    }
    fn page(&self, n: u32) -> bool {
        self.shelf.shows(&Print::of(&n.to_le_bytes())).unwrap()
    }
}
const TWO: &[(&str, &[u32])] =
    &[("Open/1.cbz", &[1, 2]), ("Open/2.cbz", &[3, 4]), ("Shy/a.cbz", &[11, 12]), ("Shy/b.cbz", &[13, 14])];
fn both(shown: &[&str], hidden: &[&str]) -> (Vec<String>, Vec<String>) {
    let own = |some: &[&str]| some.iter().map(ToString::to_string).collect();
    (own(shown), own(hidden))
}

#[test]
fn nothing_from_a_private_series_is_shown() {
    let here = Here::new(TWO);
    let (list, first) = (here.shelf.own("list").unwrap().unwrap(), here.number(false));
    assert_eq!(here.seen(), both(&["Open", "Shy"], &[]));
    assert!(here.page(11) && here.shelf.own("all newest").unwrap().is_none());
    here.hide("Shy/", true);
    assert_eq!(here.seen(), both(&["Open"], &["Shy"]));
    assert!(here.page(1) && !here.page(11) && !here.shelf.shows(&here.release("a")).unwrap());
    assert!(!here.shelf.shows(&Print::read(&list).unwrap()).unwrap(), "the old list still says what it's called");
    for (all, says) in [(false, false), (true, true)] {
        let raw = here.shelf.own(&named(all, "library")).unwrap().unwrap();
        // With the quote after it, because a signature is thousands of letters and can hold these three by chance.
        assert_eq!(raw.contains("Shy\\\""), says);
    }
    assert!(first < here.number(false) && here.number(false) < here.number(true));
    let whole = Print::read(&here.shelf.own("all list").unwrap().unwrap()).unwrap();
    assert!(!here.shelf.shows(&whole).unwrap(), "a guest got the list for your own devices");

    // Something new in it is private from the start, and nobody can tell that it came.
    let (guests, mine) = (here.shelf.own("newest").unwrap(), here.number(true));
    here.put("Shy/c.cbz", &[15, 16]);
    assert!(!here.page(15));
    here.sign();
    assert!(!here.page(15) && here.shelf.own("newest").unwrap() == guests && here.number(true) > mine);
    here.hide("Shy/", false);
    assert_eq!(here.seen(), both(&["Open", "Shy"], &[]));
    assert!(here.page(11) && here.page(15));
}

#[test]
fn it_stays_private_when_its_files_change() {
    let here = Here::new(TWO);
    here.hide("Shy/", true);
    let same = |why: &str| {
        here.sign();
        assert_eq!(here.seen().0, ["Open"], "{why}");
    };
    here.gone("Shy/a.cbz");
    same("its first chapter was deleted");
    here.put("Shy/b.cbz", &[21, 22]);
    assert!(!here.page(21));
    same("the only one left was edited");
    here.put("Shy/c.cbz", &[23, 24]);
    here.gone("Shy/b.cbz");
    same("every chapter it had is gone");
    here.gone("Shy/c.cbz");
    here.sign();
    here.put("Shy/d.cbz", &[25, 26]);
    same("the folder was empty for a while");
    here.gone("Shy/d.cbz");
    here.put("Renamed/d.cbz", &[25, 26]);
    same("the folder was renamed");
    here.put("Renamed/e.cbz", &[27, 28]);
    same("and got another chapter");
    here.gone("Renamed/d.cbz");
    same("and lost the one it was known by");
}

#[test]
fn it_stays_private_when_the_index_is_thrown_away() {
    let here = Here::new(TWO);
    here.hide("Shy/", true);
    let series = here.shelf.series_at(b"Open/").unwrap().unwrap();
    here.shelf.turn(&series, Some(crate::shelf::Way::Down)).unwrap();
    let here = here.again();
    for (path, pages) in TWO {
        here.put(path, pages);
        assert!(!here.page(pages[0]), "shown before we know whether it's private");
    }
    here.sign();
    assert_eq!(here.seen(), both(&["Open"], &["Shy"]));
    let series = here.shelf.series_at(b"Open/").unwrap().unwrap();
    assert!(here.shelf.way(&series).unwrap() == Some(crate::shelf::Way::Down), "what you chose for it was forgotten");
}

#[test]
fn one_chapter_in_two_series() {
    let files: &[(&str, &[u32])] = &[
        ("Best of/1.cbz", &[1, 2]),
        ("Best of/2.cbz", &[3, 4]),
        ("Best of/x.cbz", &[11, 12]),
        ("Shy/a.cbz", &[11, 12]),
        ("Shy/b.cbz", &[13, 14]),
        ("Open/1.cbz", &[13, 99]),
    ];
    let here = Here::new(files);
    here.hide("Shy/", true);
    assert_eq!(here.seen(), both(&["Open"], &["Best of", "Shy"]), "a private chapter was shown through another series");
    // It doesn't spread from there to the rest of that one.
    here.gone("Best of/x.cbz");
    here.sign();
    assert_eq!(here.seen(), both(&["Best of", "Open"], &["Shy"]));
    assert!(here.page(13), "a page that's in something you share too is shown");
    here.put("Best of/x.cbz", &[11, 12]);
    here.sign();
    here.hide("Best of/", false);
    assert_eq!(here.seen(), both(&["Best of", "Open"], &["Shy"]), "sharing one opened the other");
}

/// Two of your devices swap, and `to` hears.
fn tell(from: &Here, to: &Here) {
    let facts: Vec<Fact> = from.shelf.facts().unwrap();
    to.shelf.hear(&facts).unwrap();
    to.sign();
}
#[test]
fn sharing_one_on_another_device_says_nothing_about_another() {
    let here = Here::new(&[("Shy/a.cbz", &[11, 12])]);
    let there = Here::new(&[("Best of/a.cbz", &[11, 12]), ("Best of/b.cbz", &[21, 22])]);
    here.hide("Shy/", true);
    tell(&here, &there);
    assert_eq!(there.seen(), both(&[], &["Best of"]));
    there.hide("Best of/", false);
    assert_eq!(there.seen(), both(&["Best of"], &[]));
    tell(&there, &here);
    assert_eq!(here.seen(), both(&[], &["Shy"]));
}
#[test]
fn a_collection_with_most_of_it_is_still_another_series() {
    let shy: [(&str, &[u32]); 3] = [("Shy/1.cbz", &[1, 2]), ("Shy/2.cbz", &[3, 4]), ("Shy/3.cbz", &[5, 6])];
    let mut most: Vec<(&str, &[u32])> = vec![("Best of/y.cbz", &[21, 22])];
    most.extend([("Best of/1.cbz", shy[0].1), ("Best of/2.cbz", shy[1].1), ("Best of/3.cbz", shy[2].1)]);
    let (here, there) = (Here::new(&shy), Here::new(&most));
    here.hide("Shy/", true);
    tell(&here, &there);
    there.hide("Best of/", false);
    assert_eq!(there.seen(), both(&["Best of"], &[]));
    tell(&there, &here);
    assert_eq!(here.seen(), both(&[], &["Shy"]));
}
#[test]
fn sharing_one_leaves_what_another_keeps_private_in_a_third() {
    let here = Here::new(&[
        ("Dark/d.cbz", &[41, 42]),
        ("Shy/a.cbz", &[11, 12]),
        ("Shy/b.cbz", &[13, 14]),
        ("Best of/a.cbz", &[11, 12]),
        ("Best of/b.cbz", &[13, 14]),
        ("Best of/d.cbz", &[41, 42]),
    ]);
    here.hide("Dark/", true);
    here.hide("Shy/", true);
    here.hide("Shy/", false);
    assert_eq!(here.seen(), both(&["Shy"], &["Best of", "Dark"]));
}
#[test]
fn two_with_one_name_are_chosen_apart() {
    let here = Here::new(&[("A/Shy/1.cbz", &[1, 2]), ("B/Shy/1.cbz", &[3, 4])]);
    here.hide("A/Shy/", true);
    assert!(!here.page(3), "it has the same name, so it's private until you say");
    here.hide("B/Shy/", true);
    here.hide("A/Shy/", false);
    assert!(here.page(1) && !here.page(3));
}
#[test]
fn another_device_knows_it_by_its_name() {
    let (here, there) = (Here::new(TWO), Here::new(&[("Mine/Shy/9.cbz", &[91, 92]), ("Open/8.cbz", &[81, 82])]));
    here.hide("Shy/", true);
    tell(&here, &there);
    assert_eq!(there.seen(), both(&["Open"], &["Shy"]), "it has other chapters of the same series");
    there.hide("Mine/Shy/", false);
    tell(&there, &here);
    assert_eq!(here.seen(), both(&["Open", "Shy"], &[]));
}
#[test]
fn sharing_it_again_lets_go_of_all_it_took_along() {
    let mut files = TWO.to_vec();
    files.extend::<[(&str, &[u32]); 3]>([
        ("Best of/a.cbz", &[11, 12]),
        ("Best of/b.cbz", &[13, 14]),
        ("Best of/c.cbz", &[31, 32]),
    ]);
    let here = Here::new(&files);
    here.hide("Shy/", true);
    assert_eq!(here.seen(), both(&["Open"], &["Best of", "Shy"]));
    here.hide("Best of/", false);
    assert_eq!(here.seen(), both(&["Best of", "Open"], &["Shy"]));
    here.hide("Best of/", true);
    here.hide("Shy/", false);
    assert_eq!(here.seen().1, ["Best of"], "you chose that one yourself");
    let here = Here::new(&files);
    here.hide("Shy/", true);
    here.hide("Shy/", false);
    assert_eq!(here.seen(), both(&["Best of", "Open", "Shy"], &[]));
}
#[test]
fn a_chapter_you_shared_once_changes_nothing_where_it_goes() {
    let here = Here::new(TWO);
    here.hide("Open/", true);
    here.hide("Open/", false);
    here.hide("Shy/", true);
    ["Shy/a.cbz", "Shy/b.cbz", "Open/1.cbz"].iter().for_each(|path| here.gone(path));
    here.put("Shy/1.cbz", &[1, 2]);
    here.sign();
    assert_eq!(here.seen(), both(&["Open"], &["Shy"]));
}
#[test]
fn a_long_series_can_be_private() {
    let names: Vec<_> = (0..100u32).map(|n| (format!("Long/{n}.cbz"), [n * 2, n * 2 + 1])).collect();
    let files: Vec<(&str, &[u32])> = names.iter().map(|(name, pages)| (name.as_str(), &pages[..])).collect();
    let (here, there) = (Here::new(&files), Here::new(&files));
    here.hide("Long/", true);
    tell(&here, &there);
    assert_eq!((here.seen(), there.seen()), (both(&[], &["Long"]), both(&[], &["Long"])));
}

#[test]
fn another_device_says_so() {
    let (here, there) = (Here::new(TWO), Here::new(&[("Elsewhere/a.cbz", &[11, 12]), ("Elsewhere/b.cbz", &[13, 14])]));
    here.hide("Shy/", true);
    there.shelf.hear(&here.shelf.facts().unwrap()).unwrap();
    assert!(!there.page(11), "it was heard, and still shown until the next look");
    there.sign();
    assert_eq!(there.seen(), both(&[], &["Elsewhere"]));
    there.put("Elsewhere/c.cbz", &[15, 16]);
    there.sign();
    assert_eq!(there.seen(), both(&[], &["Elsewhere"]));
    std::thread::sleep(std::time::Duration::from_millis(5));
    there.hide("Elsewhere/", false);
    tell(&there, &here);
    here.sign();
    assert_eq!(here.seen(), both(&["Open"], &["Shy"]), "it has another name here, so you didn't mean this one");
    here.hide("Shy/", false);
    tell(&here, &there);
    assert_eq!((here.seen().1, there.seen()), (vec![], both(&["Elsewhere"], &[])));
}

#[test]
fn a_save_between_signing_batches_survives_an_interruption_and_private_pages_stay_hidden() {
    let here = Here::new(TWO);
    here.hide("Shy/", true);
    let shelf = &here.shelf;
    let old = shelf.own("newest").unwrap();
    let change = shelf.begin().unwrap();
    here.put("Open/Copy.cbz", &[11, 12]);
    for n in 1..128 {
        here.put(&format!("More/{n}.cbz"), &[100 + n]);
    }
    here.put("More/Stop.cbz", &[999]);
    change.commit().unwrap();
    let stop = "create temp trigger stop before update of release on work when new.title = 'Stop'
        begin select raise(abort, 'interrupted'); end";
    shelf.db.run(stop, []).unwrap();
    let key = SecretKey::from_bytes([[1; 32]; 2]);
    let err = crate::sign::publish(shelf, &key, "Mine").unwrap_err();
    assert!(err.to_string().contains("interrupted"));
    let copy = shelf.works(&[], 200).unwrap().into_iter().find(|w| w.title == "Copy").unwrap().release.unwrap();
    assert!(!here.page(11) && !shelf.shows(&copy).unwrap());
    assert_eq!(shelf.own("newest").unwrap(), old);
    let other = shelf.again(&here.home).unwrap();
    let book = other.works(&[], 200).unwrap().into_iter().find(|w| w.release == Some(copy)).unwrap();
    other.read_to(&book, 2, false).unwrap();
    other.mark(&book, 1, false).unwrap();
    drop(other);
    let again = shelf.again(&here.home).unwrap();
    crate::sign::publish(&again, &key, "Mine").unwrap();
    assert!(again.unsigned(1).unwrap().is_empty());
    assert!(!again.shows(&copy).unwrap() && !here.page(11));
    assert_eq!(again.marks_in(&book).unwrap(), [1]);
    assert!(again.opened().unwrap().iter().any(|r| r.0 == copy && r.1 == 2));
}
