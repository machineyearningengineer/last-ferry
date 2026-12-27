//! What you said about a series is found again on every device, and never lands on another one.
use super::super::hidden::tests::Here;
use super::*;
use proptest::prelude::*;

const A: Id = [1; 16];
const B: Id = [2; 16];

impl Here {
    pub(in crate::shelf) fn at(&self, place: &str) -> Series {
        self.shelf.series_at(format!("{place}/").as_bytes()).unwrap().unwrap()
    }
    /// A chapter, without the time it takes to sign it.
    fn add(&self, file: &str, page: u32) {
        self.put(file, &[page]);
        let work = self.shelf.db.one("select id from work where place = ?", [file.as_bytes()], |r| r.get(0));
        self.shelf.recall(work.unwrap().unwrap(), &crate::shelf::same([Print::of(&page.to_le_bytes())])).unwrap();
        self.shelf.veil().unwrap();
    }
    fn make(&self, id: &Id, title: &str, links: &[&str]) {
        let says = links.iter().map(|link| ("link", spot(link), link.to_string()));
        let all = [("entry", 0, "comic".into()), ("title", 0, title.into())].into_iter().chain(says);
        self.shelf.note(id, all, self.shelf.tick().unwrap()).unwrap();
    }
    fn say(&self, place: &str, id: &Id, yes: bool) {
        let (series, at) = (self.at(place), self.shelf.tick().unwrap());
        if yes { self.shelf.join(&series, id, at) } else { self.shelf.part(&series, &[*id], at) }.unwrap();
    }
    pub(in crate::shelf) fn hears(&self, other: &Here) {
        self.shelf.hear(&other.shelf.facts().unwrap()).unwrap();
    }
    /// The entry a series goes by here.
    fn goes(&self, place: &str) -> Option<Id> {
        let all = self.shelf.entries().unwrap();
        self.shelf.about_which(&all).unwrap().get(&self.at(place).id).map(|n| all[*n].id)
    }
}

#[test]
fn another_device_finds_it_whatever_its_folder_is_called() {
    let desk = Here::new(&[("Garden/1.cbz", &[1, 2]), ("Garden/2.cbz", &[3, 4]), ("Other/1.cbz", &[9])]);
    let phone = Here::new(&[("night_garden/2.cbz", &[3, 4]), ("Other/1.cbz", &[9])]);
    desk.make(&A, "Night Garden", &[]);
    desk.say("Garden", &A, true);
    phone.hears(&desk);
    assert_eq!([desk.goes("Garden"), phone.goes("night_garden")], [Some(A); 2]);
    assert_eq!([desk.goes("Other"), phone.goes("Other")], [None; 2]);
    // A new chapter is told what it's from, so it can lead another device there too.
    desk.put("Garden/3.cbz", &[5, 6]);
    desk.sign();
    desk.shelf.veil().unwrap();
    let late = Here::new(&[("Late/3.cbz", &[5, 6])]);
    late.hears(&desk);
    assert_eq!(late.goes("Late"), Some(A));
    // Off on one is off on all of them, and a chapter that comes later doesn't bring it back.
    desk.say("Garden", &A, false);
    late.hears(&desk);
    desk.put("Garden/4.cbz", &[7]);
    desk.sign();
    desk.hears(&late);
    assert_eq!([desk.goes("Garden"), late.goes("Late")], [None; 2]);
    late.say("Late", &A, true);
    desk.hears(&late);
    assert_eq!(late.goes("Late"), Some(A));
}

#[test]
fn two_with_one_name_are_told_apart() {
    let here = Here::new(&[("a/Same/1.cbz", &[1]), ("b/Same/1.cbz", &[2]), ("c/Same/1.cbz", &[3])]);
    here.make(&A, "Same", &[]);
    here.make(&B, "Same", &[]);
    here.say("a/Same", &A, true);
    here.say("b/Same", &B, true);
    here.say("c/Same", &A, true);
    assert_eq!(["a/Same", "b/Same", "c/Same"].map(|place| here.goes(place)), [Some(A), Some(B), Some(A)]);
    here.say("a/Same", &A, false);
    assert_eq!(["a/Same", "b/Same", "c/Same"].map(|place| here.goes(place)), [None, Some(B), Some(A)]);
}

#[test]
fn the_last_thing_you_said_counts_for_all_its_numbers() {
    let files: &[(&str, &[u32])] = &[("a/Same/1.cbz", &[1]), ("b/Same/1.cbz", &[2])];
    let (desk, phone) = (Here::new(files), Here::new(files));
    [&desk, &phone].iter().for_each(|here| here.make(&A, "Same", &[]));
    desk.say("a/Same", &A, true);
    phone.say("b/Same", &A, true);
    desk.hears(&phone);
    // They were said on the same number. So the one you take off gets a number of its own, and the other one stays.
    desk.say("a/Same", &A, false);
    assert_eq!(["a/Same", "b/Same"].map(|place| desk.goes(place)), [None, Some(A)]);
    phone.hears(&desk);
    assert_eq!(["a/Same", "b/Same"].map(|place| phone.goes(place)), [None, Some(A)]);
}

#[test]
fn a_name_is_the_same_whichever_computer_wrote_it() {
    // One letter each, or a letter with its mark beside it.
    let (mac, linux) = ("Cafe\u{301} か\u{3099}", "Café が");
    let desk = Here::new(&[(&format!("{mac}/1.cbz"), &[1]), (&format!("{mac}/2.cbz"), &[2])]);
    let phone = Here::new(&[(&format!("{linux}/2.cbz"), &[2]), (&format!("{linux}/9.cbz"), &[9])]);
    desk.make(&A, "Café", &[]);
    desk.say(mac, &A, true);
    phone.hears(&desk);
    phone.shelf.veil().unwrap();
    // By its name, so its other chapter is told too.
    let same = "select 1 from yours.fact join work on same = about where what = 'is' and place like '%9.cbz'";
    assert!(phone.shelf.db.one(same, [], |_| Ok(())).unwrap().is_some());
    desk.shelf.keep_private(&desk.at(mac), true).unwrap();
    let alone = Here::new(&[(&format!("{linux}/7.cbz"), &[7])]);
    alone.hears(&desk);
    assert!(alone.shelf.is_private(&alone.at(linux)).unwrap(), "a private name was taken for another");
}

#[test]
fn a_chapter_with_other_pages_is_still_about_the_same() {
    // A book in one file has only that chapter to be known by.
    let here = Here::new(&[("Book.cbz", &[1, 2, 3])]);
    let book = || here.shelf.series_at(b"Book.cbz").unwrap().unwrap();
    here.make(&A, "Book", &[]);
    here.shelf.join(&book(), &A, here.shelf.tick().unwrap()).unwrap();
    let goes = || {
        let all = here.shelf.entries().unwrap();
        here.shelf.about_which(&all).unwrap().contains_key(&book().id)
    };
    assert!(goes());
    here.put("Book.cbz", &[1, 2, 4]);
    here.sign();
    here.shelf.veil().unwrap();
    assert!(goes(), "its file changed");
}

#[test]
fn what_says_the_same_link_is_one_thing() {
    let here = Here::new(&[("Garden/1.cbz", &[1])]);
    let one = || {
        let mut all = here.shelf.entries().unwrap();
        assert_eq!(all.len(), 1);
        all.remove(0)
    };
    here.make(&B, "Night Garden", &["anilist:7"]);
    here.make(&A, "Yoru no Niwa", &["anilist:7", "mal/manga:9"]);
    assert_eq!((one().id, one().every, one().told("title")), (A, vec![A, B], "Yoru no Niwa"));
    let (all, at) = (one().every, here.shelf.tick().unwrap());
    here.say("Garden", &B, true);
    assert_eq!(here.goes("Garden"), Some(A));
    all.iter().for_each(|id| here.shelf.note(id, [("off", 0, "1".into())], at).unwrap());
    assert!(one().off && here.goes("Garden").is_none());
    // One that's still there isn't dragged off by the link it shares.
    here.make(&[3; 16], "Again", &["anilist:7"]);
    assert_eq!(here.shelf.entries().unwrap().iter().filter(|one| one.off).count(), 1);
    // A third that knows two links puts the others together.
    let here = Here::new(&[]);
    here.make(&A, "a", &["x:1"]);
    here.make(&B, "b", &["y:1"]);
    assert_eq!(here.shelf.entries().unwrap().len(), 2);
    here.make(&[3; 16], "c", &["x:1", "y:1"]);
    assert_eq!(here.shelf.entries().unwrap()[0].every.len(), 3);
}

#[test]
fn thousands_of_them_are_read_at_once() {
    let here = Here::new(&[]);
    let change = here.shelf.begin().unwrap();
    for n in 0..1500u32 {
        let id = by_link(&format!("anilist:{n}"));
        here.make(&id, &format!("Thing {n}"), &[&format!("anilist:{n}"), &format!("mal/manga:{n}")]);
        if n < 200 {
            (0..5).for_each(|c| here.put(&format!("Thing {n}/{c}.cbz"), &[n * 5 + c + 1]));
        }
    }
    change.commit().unwrap();
    here.sign();
    let change = here.shelf.begin().unwrap();
    (0..200u32).for_each(|n| here.say(&format!("Thing {n}"), &by_link(&format!("anilist:{n}")), true));
    change.finish().unwrap();
    let all = here.shelf.entries().unwrap();
    assert_eq!((all.len(), here.shelf.about_which(&all).unwrap().len()), (1500, 200));
}

/// Something you do, on one of three devices: put a chapter in a series, say what a series is, or tell another device.
#[derive(Clone, Debug)]
enum Do {
    Put(usize, usize, usize),
    Say(usize, usize, bool, bool),
    Tell(usize, usize),
}
fn some() -> impl Strategy<Value = Do> {
    prop_oneof![
        1 => (0..3usize, 0..4usize, 0..3usize).prop_map(|(d, s, c)| Do::Put(d, s, c)),
        2 => (0..3usize, 0..4usize, any::<bool>(), any::<bool>()).prop_map(|(d, s, e, yes)| Do::Say(d, s, e, yes)),
        2 => (0..3usize, 0..3usize).prop_map(|(a, b)| Do::Tell(a, b)),
    ]
}
/// The third device calls the first series something else. Two have one name, and "Best" has chapters of the first.
const CALLED: [[&str; 4]; 3] =
    [["Sea", "x/Sun", "y/Sun", "Best"], ["Sea", "x/Sun", "y/Sun", "Best"], ["Ocean", "x/Sun", "y/Sun", "Best"]];
const PAGES: [[u32; 3]; 4] = [[1, 2, 3], [11, 12, 13], [21, 22, 23], [1, 2, 31]];

proptest! {
    #![proptest_config(ProptestConfig { cases: 60, ..ProptestConfig::default() })]
    #[test]
    fn devices_agree_and_what_you_say_is_only_about_what_you_said_it_of(all in proptest::collection::vec(some(), 1..14)) {
        let devices = CALLED.map(|_| Here::new(&[]));
        let put = |d: usize, s: usize, c: usize| devices[d].add(&format!("{}/{c}.cbz", CALLED[d][s]), PAGES[s][c]);
        (0..3).for_each(|d| (0..4).for_each(|s| put(d, s, 0)));
        for (id, title) in [(A, "Sea"), (B, "Sun")] {
            devices.iter().for_each(|d| d.shelf.note(&id, [("entry", 0, "comic".into()), ("title", 0, title.into())], 1).unwrap());
        }
        let seen = |d: usize| CALLED[d].map(|name| {
            let view = |id: Id| devices[d].shelf.view(&id).unwrap().claims();
            [A, B].map(|id| view(id).iter().any(|c| c.series == devices[d].at(name).id))
        });
        for one in all {
            match one {
                Do::Put(d, s, c) => put(d, s, c),
                Do::Tell(a, b) => devices[b].hears(&devices[a]),
                Do::Say(d, s, b, yes) => {
                    let before = seen(d);
                    devices[d].say(CALLED[d][s], if b { &B } else { &A }, yes);
                    let after = seen(d);
                    prop_assert_eq!(after[s][usize::from(b)], yes, "it doesn't show at once");
                    for (n, (old, new)) in before.iter().zip(&after).enumerate() {
                        for e in 0..2 {
                            // One that went along by its chapters stops when the real one is said.
                            let fine = old[e] == new[e] || (yes && old[e]);
                            prop_assert!((n, e) == (s, usize::from(b)) || fine, "it was said of another");
                        }
                    }
                }
            }
        }
        (0..3).for_each(|d| (0..4).for_each(|s| (0..3).for_each(|c| put(d, s, c))));
        for _ in 0..3 {
            for (a, b) in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)] {
                devices[b].hears(&devices[a]);
            }
        }
        // The two with the same folders. The third may see more names for one series, and it hears the same facts.
        prop_assert_eq!(seen(0), seen(1));
        prop_assert_eq!(devices[0].shelf.facts().unwrap(), devices[2].shelf.facts().unwrap());
    }
}

#[test]
fn the_numbers_are_the_ones_the_spec_gives() {
    let spec = include_str!("../../../../spec/README.md");
    let id = by_link("anilist:30013");
    let all = [crate::answers::hex(&id), spot("anilist:30013").to_string(), named(&id, " One Piece").to_string()];
    all.iter().for_each(|one| assert!(spec.contains(&format!("`{one}`")), "{one}"));
}

#[test]
fn a_renamed_series_needs_more_than_half_the_distinct_known_chapters() {
    let desk = Here::new(&[("Sea/1.cbz", &[1]), ("Sea/2.cbz", &[2]), ("Sea/3.cbz", &[3]), ("Sea/4.cbz", &[4])]);
    desk.make(&A, "Sea", &[]);
    desk.say("Sea", &A, true);
    let phone = Here::new(&[
        ("Bay/1.cbz", &[1]),
        ("Gulf/1.cbz", &[1]),
        ("Bay/copy.cbz", &[1]),
        ("Bay/2.cbz", &[2]),
        ("Bay/5.cbz", &[5]),
        ("Gulf/5.cbz", &[5]),
    ]);
    phone.put("Bay/unknown.cbz", &[6]);
    phone.hears(&desk);
    // Two of four on the desk, but two of three here. Gulf has exactly half.
    assert_eq!(phone.goes("Bay"), Some(A));
    assert_eq!(phone.goes("Gulf"), None);
    phone.sign();
    assert_eq!(phone.goes("Bay"), None);
}
