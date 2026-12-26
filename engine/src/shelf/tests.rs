//! A shelf with thousands of works answers as quickly as a small one. `db.rs` stops any question that reads more than it
//! returns, so running each one here is the test.
use super::*;
use crate::{
    about::{About, Kind},
    scan,
};
use ferry_core::{Picture, SecretKey, picture::Size};
use proptest::prelude::*;

pub(super) struct Temp(pub(super) PathBuf);
impl Temp {
    pub(super) fn new() -> Temp {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Temp(std::env::temp_dir().join(format!("ferry-shelf-{}-{n}", std::process::id())))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
pub(super) fn stamp(n: i64) -> Stamp {
    Stamp { size: n, changed: n, touched: n, inode: n }
}
pub(super) fn holds(pages: &[u32]) -> Opened {
    let size = Size { wide: 800, tall: 1200 };
    let page = |n: &u32| Found {
        name: format!("{n}.png"),
        print: Print::of(&n.to_le_bytes()),
        kind: Picture::Png.into(),
        size,
        bytes: 100,
        start: 0,
        packed: 100,
        squeezed: false,
    };
    Opened { pages: pages.iter().map(page).collect(), about: Some(About::default()), ..Opened::default() }
}

#[test]
fn an_index_is_named_by_the_way_there() {
    let to = |home, root| way(Path::new(home), Path::new(root));
    assert_eq!(to("/a/1/lib/ferry", "/a/1/Comics"), Path::new("../../Comics"));
    assert_eq!(to("/a/1/lib/ferry", "/a/1/Comics"), to("/b/2/lib/ferry", "/b/2/Comics"), "the app moved");
    let all = ["/x", "/a/x", "/a/h/x", "/a/h", "/a", "/"].map(|root| to("/a/h", root));
    assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), 6, "two folders share an index");
}

#[test]
fn work_matches_what_it_returns_on_a_big_shelf() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let change = shelf.begin().unwrap();
    for n in 0..3000u32 {
        let path = format!("/comics/Series {}/Chapter {}.cbz", n / 50, n % 50);
        shelf.save(Path::new(&path), stamp(n.into()), &holds(&[n * 2, n * 2 + 1, 1_000_000])).unwrap();
    }
    shelf.set("known", "1").unwrap();
    for n in 0..500u32 {
        shelf.save(Path::new(&format!("/comics/Loose/{n}.png")), stamp(1), &holds(&[n])).unwrap();
    }
    change.commit().unwrap();

    let screen = shelf.works(&[], 20).unwrap();
    assert_eq!((screen.len(), screen[0].title.as_str()), (20, "Loose"));
    assert_eq!(shelf.works(&screen[19].spot, 1).unwrap()[0].title, "Chapter 19");
    let loose: Vec<Print> = shelf.pages_of(screen[0].id).unwrap().iter().map(|f| f.print).collect();
    assert_eq!(loose, (0..500u32).map(|n| Print::of(&n.to_le_bytes())).collect::<Vec<_>>());
    let some = shelf.series(&[], 3).unwrap();
    let says = |s: &Series| (s.title.clone(), s.works);
    let want = [("Loose", 1), ("Series 0", 50), ("Series 1", 50)].map(|(t, n)| (t.to_string(), n));
    assert_eq!(some.iter().map(says).collect::<Vec<_>>(), want);
    assert_eq!(some[1].cover, Some(Print::of(&0u32.to_le_bytes())));
    let end = shelf.sifted(&Sift::default(), &[], 3).unwrap().1.unwrap();
    assert_eq!(shelf.series(&end, 1).unwrap()[0].title, "Series 2");
    sift::tests::every_way(&shelf);
    let inside = shelf.chapters_in(&some[2].place, &[], 5).unwrap();
    assert_eq!(
        inside.iter().map(|c| c.work.title.as_str()).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4].map(|n| format!("Chapter {n}"))
    );
    assert_eq!(shelf.chapters_in(&some[2].place, &inside[4].spot, 100).unwrap().len(), 45);
    assert_eq!(shelf.series_with(&[inside[0].work.id]).unwrap(), [some[2].id]);
    assert_eq!(shelf.places(&Print::of(&7u32.to_le_bytes())).unwrap().len(), 2);
    assert_eq!(shelf.pages(Path::new("/comics/Series 0/Chapter 1.cbz")).unwrap().len(), 3);

    let key = SecretKey::from_bytes([[1; 32]; 2]);
    crate::sign::publish(&shelf, &key, "Big").unwrap();
    let first = shelf.own("library").unwrap();
    crate::sign::publish(&shelf, &key, "Big").unwrap();
    assert_eq!(shelf.own("library").unwrap(), first, "nothing changed, so nothing should be signed again");
    assert_eq!(shelf.items().unwrap().len(), 3001);
    let print = shelf.items().unwrap()[0].item.release;
    assert!(shelf.release(&print).unwrap().is_some());

    let same = Path::new("/comics/Series 0/Chapter 0.cbz");
    shelf.save(same, stamp(9), &holds(&[0, 1, 1_000_000])).unwrap();
    assert!(shelf.unsigned(1).unwrap().is_empty(), "looking again at the same pages took back their list");

    shelf.forget(Path::new("/comics/Series 0/Chapter 1.cbz")).unwrap();
    let news = shelf.news(0, 10).unwrap();
    assert_eq!(news.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(), ["work.added", "work.removed"]);
    assert_eq!(shelf.total().unwrap().works, 3000);
    assert!(shelf.troubles().unwrap().is_empty() && shelf.stamps().unwrap().len() == 3499);
    crate::sign::publish(&shelf, &key, "Big").unwrap();
    assert_ne!(shelf.own("library").unwrap(), first);
}

#[test]
fn anything_a_comic_says_about_itself_finds_it() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let says = |names: &[(Kind, &str)]| About {
        names: names.iter().map(|(k, n)| (*k, n.to_string())).collect(),
        leftward: true,
        ..About::default()
    };
    let put = |path: &str, n, names: &[(Kind, &str)]| {
        shelf.save(Path::new(path), stamp(1), &Opened { about: Some(says(names)), ..holds(&[n]) }).unwrap()
    };
    put("/comics/Night Garden/Chapter 1.cbz", 1, &[(Kind::Also, "夜の庭"), (Kind::Person, "Ann Lee")]);
    put("/comics/Night Garden/Chapter 2.cbz", 2, &[(Kind::Work, "The Lamplighter"), (Kind::Person, "Ann Lee")]);
    put("/comics/Garden of Salt.cbz", 3, &[(Kind::Tag, "Garden")]);
    let ask = |words: &str| {
        let (hits, guess) = shelf.find(words, 10).unwrap();
        (hits.into_iter().map(|h| (h.series.title, h.kind)).collect::<Vec<_>>(), guess)
    };
    let (night, salt) = (|k| ("Night Garden".to_string(), k), |k| ("Garden of Salt".to_string(), k));
    assert_eq!(
        ask("garden"),
        (vec![salt(Kind::Tag), night(Kind::Series)], false),
        "the whole of a tag beats part of a name"
    );
    assert_eq!(ask("庭"), (vec![night(Kind::Also)], false));
    assert_eq!(ask("lee"), (vec![night(Kind::Person)], false));
    assert_eq!(ask("lamp"), (vec![night(Kind::Work)], false));
    assert_eq!(ask("nihgt gardn"), (vec![night(Kind::Series)], true));
    assert_eq!(ask("zzzz"), (vec![], true));
    assert_eq!(ask("?"), (vec![], false));
    assert!(shelf.works(&[], 9).unwrap().iter().all(|w| w.leftward));

    // The same pages, and somebody corrected the name.
    put("/comics/Night Garden/Chapter 2.cbz", 2, &[(Kind::Work, "The Lighthouse")]);
    assert_eq!(ask("lamplighter").0, []);
    assert_eq!(ask("lighthouse"), (vec![night(Kind::Work)], false));
    shelf.forget(Path::new("/comics/Night Garden/Chapter 1.cbz")).unwrap();
    assert_eq!(ask("lee").0, [], "nobody says it any more");
}

#[test]
fn your_place_survives_everything_but_a_new_book() {
    let t = Temp::new();
    let (home, root) = (t.0.join("home"), Path::new("/comics"));
    let shelf = Shelf::open(&home, root).unwrap();
    let put = |path: &str, pages: &[u32]| shelf.save(Path::new(path), stamp(1), &holds(pages)).unwrap();
    let sign = |shelf: &Shelf| crate::sign::publish(shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    for n in 1..=3 {
        put(&format!("/comics/Low Tide/{n}.cbz"), &[n * 10, n * 10 + 1, n * 10 + 2]);
    }
    sign(&shelf);
    let work =
        |shelf: &Shelf, title: &str| shelf.works(&[], 99).unwrap().into_iter().find(|w| w.title == title).unwrap();
    let now = |shelf: &Shelf| {
        shelf.reading(9).unwrap().into_iter().map(|(s, w)| (s.done, w.title, w.at.page)).collect::<Vec<_>>()
    };
    assert_eq!(now(&shelf), []);
    let at = |page, done| crate::shelf::yours::At { page: Some(page), done };
    assert_eq!(shelf.read_to(&work(&shelf, "1"), 2, false).unwrap(), at(2, false));
    assert_eq!(now(&shelf), [(0, "1".into(), Some(2))]);
    assert_eq!(shelf.preview(&work(&shelf, "1")).unwrap(), Some(Print::of(&11_u32.to_le_bytes())));
    assert_eq!(
        shelf.read_to(&work(&shelf, "1"), 3, true).unwrap(),
        at(3, false),
        "skipping to the end isn't reading it"
    );
    assert_eq!(shelf.read_to(&work(&shelf, "1"), 99, false).unwrap(), at(3, true));
    assert_eq!(now(&shelf), [(1, "2".into(), None)], "finished, so the next one");
    assert_eq!(shelf.preview(&work(&shelf, "2")).unwrap(), None);
    assert_eq!(shelf.read_to(&work(&shelf, "1"), 1, false).unwrap(), at(1, true), "reading it again doesn't undo that");
    assert_eq!(now(&shelf), [(1, "1".into(), Some(1))]);
    shelf.mark(&work(&shelf, "1"), 2, false).unwrap();
    shelf.mark(&work(&shelf, "1"), 2, false).unwrap();

    // Renamed, and another copy of the same pages.
    shelf.forget(Path::new("/comics/Low Tide/1.cbz")).unwrap();
    assert!(shelf.marks(i64::MAX, 9).unwrap().is_empty() && now(&shelf).is_empty());
    put("/comics/Low Tide/One.cbz", &[10, 11, 12]);
    put("/comics/Copy.cbz", &[10, 11, 12]);
    sign(&shelf);
    assert_eq!((work(&shelf, "One").at, work(&shelf, "Copy").at), (at(1, true), at(1, true)));
    assert_eq!(shelf.marks(i64::MAX, 9).unwrap().iter().map(|m| m.page).collect::<Vec<_>>(), [2]);
    // The index is thrown away.
    let copy = Shelf::open(&home, Path::new("/comics/")).unwrap();
    drop(copy);
    for f in
        std::fs::read_dir(&home).unwrap().flatten().filter(|f| !f.file_name().to_string_lossy().starts_with("yours"))
    {
        std::fs::remove_file(f.path()).unwrap();
    }
    let shelf = Shelf::open(&home, root).unwrap();
    shelf.save(Path::new("/comics/Low Tide/One.cbz"), stamp(1), &holds(&[10, 11, 12])).unwrap();
    sign(&shelf);
    assert_eq!(work(&shelf, "One").at, at(1, true));
    // One page was fixed, so it's still the same book.
    shelf.save(Path::new("/comics/Low Tide/One.cbz"), stamp(2), &holds(&[10, 11, 13])).unwrap();
    sign(&shelf);
    assert_eq!(work(&shelf, "One").at, at(1, true));
    // Different pages are a different book.
    shelf.save(Path::new("/comics/Low Tide/One.cbz"), stamp(3), &holds(&[20, 21])).unwrap();
    sign(&shelf);
    assert_eq!(work(&shelf, "One").at, Default::default());
    let series = shelf.series(&[], 9).unwrap();
    shelf.turn(&series[0], Some(Way::Rtl)).unwrap();
    assert_eq!(shelf.way(&series[0]).unwrap(), Some(Way::Rtl));
    shelf.turn(&series[0], None).unwrap();
    assert_eq!(shelf.way(&series[0]).unwrap(), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    /// How many you've read is kept as you go, and it's always what counting would say.
    #[test]
    fn read_counts_are_right(steps in prop::collection::vec((0..4u32, 0..5u8, 1..5u32), 1..40)) {
        let t = Temp::new();
        let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
        let path = |n: u32| PathBuf::from(format!("/comics/{}/{n}.cbz", n / 2));
        for (n, what, page) in steps {
            let work = shelf.works(&[], 99).unwrap().into_iter().find(|w| w.title == n.to_string());
            match (what, work) {
                (0, _) => shelf.forget(&path(n)).unwrap(),
                // Two of them have the same pages, so reading one reads the other.
                (1, _) | (_, None) => shelf.save(&path(n), stamp(1), &holds(&[n % 3, 50, 51])).unwrap(),
                (2, Some(w)) => drop(shelf.unread(&w).unwrap()),
                (_, Some(w)) => drop(shelf.read_to(&w, page, what == 3).unwrap()),
            }
            crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
            for s in shelf.series(&[], 99).unwrap() {
                let all = shelf.chapters_in(&s.place, &[], 99).unwrap();
                prop_assert!(all.iter().all(|c| c.done == c.work.at.done || c.others.iter().any(|w| w.at.done)));
                prop_assert_eq!(s.done, all.iter().filter(|c| c.done).count() as u64);
                prop_assert_eq!(s.chapters, all.len() as u64);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    /// The running counts always match counting everything from the start.
    #[test]
    fn counts_kept_as_we_go_are_right(steps in prop::collection::vec((0..6u8, prop::collection::vec(0..8u32, 0..5), any::<bool>()), 1..40)) {
        let t = Temp::new();
        let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
        let mut real = std::collections::BTreeMap::new();
        for (file, pages, keep) in steps {
            let path = PathBuf::from(if file < 2 { format!("/comics/{file}.cbz") } else if file == 2 { "/comics/A/2.cbz".into() } else { format!("/comics/loose/{file}.png") });
            if keep {
                shelf.save(&path, stamp(1), &holds(&pages)).unwrap();
                real.insert(path, pages);
            } else {
                shelf.forget(&path).unwrap();
                real.remove(&path);
            }
            let all: Vec<u32> = real.values().flatten().copied().collect();
            let different = all.iter().collect::<std::collections::BTreeSet<_>>().len();
            let cbz = real.iter().filter(|(p, pages)| scan::archive(p) && !pages.is_empty()).count();
            let loose = real.iter().any(|(p, pages)| !scan::archive(p) && !pages.is_empty());
            let want = Total { works: cbz as u64 + u64::from(loose), pages: all.len() as u64, bytes: all.len() as u64 * 100, twice: (all.len() - different) as u64 * 100 };
            prop_assert_eq!(shelf.total().unwrap(), want);
            let works = shelf.works(&[], 100).unwrap();
            let series = shelf.series(&[], 100).unwrap();
            prop_assert!(series.iter().all(|s| s.works > 0 && s.cover.is_some()), "a series with nothing in it");
            prop_assert_eq!(series.iter().map(|s| s.works).sum::<u64>(), want.works);
            for s in &series {
                let (hits, guess) = shelf.find(&s.title, 100).unwrap();
                prop_assert!(!guess && hits.iter().any(|h| h.series.id == s.id), "{} can't be found", s.title);
            }
            let names: i64 = shelf.db.one("select count(distinct name) - (select count(*) from name) from said", [], |r| r.get(0)).unwrap().unwrap();
            prop_assert_eq!(names, 0, "a name nobody says any more");
            prop_assert_eq!(works.iter().map(|w| w.pages).sum::<u64>(), want.pages);
        }
    }
}

/// Mihon and others put the note beside the pictures, not inside a CBZ.
#[test]
fn a_folder_of_pictures_can_say_what_it_is() {
    let t = Temp::new();
    let (root, one) = (t.0.join("Comics"), t.0.join("Comics/Blue Hour/Chapter 1"));
    std::fs::create_dir_all(&one).unwrap();
    let picture = |n: u8| {
        let size = [0, 0, 3, 32, 0, 0, 4, 176];
        [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &size, &[8, 2, 0, 0, 0, 0, 0, 0, n]].concat()
    };
    let note = |name: &str| {
        format!("<ComicInfo><Title>{name}</Title><Translator>Moth</Translator><Summary>A lamp.</Summary></ComicInfo>")
    };
    let shelf = Shelf::open(&t.0.join("home"), &root).unwrap();
    let look = || {
        scan::scan(&shelf, scan::Look::New, None).unwrap();
        let sql = "select name || '/' || maker || '/' || blurb from work order by spot";
        shelf.db.all(sql, [], |r| r.get::<_, String>(0)).unwrap()
    };
    // A note on its own isn't a comic.
    std::fs::write(one.join("ComicInfo.xml"), note("Fog")).unwrap();
    assert!(look().is_empty());
    std::fs::write(one.join("1.png"), picture(1)).unwrap();
    assert_eq!(look(), ["Fog/Moth/A lamp."], "the note came first");
    std::fs::write(one.join("ComicInfo.xml"), note("Thick fog")).unwrap();
    std::fs::write(one.join("2.png"), picture(2)).unwrap();
    assert_eq!(look(), ["Thick fog/Moth/A lamp."], "the note changed");
    std::fs::remove_file(one.join("ComicInfo.xml")).unwrap();
    assert_eq!(look(), ["//"], "the note went");
    std::fs::write(one.join("ComicInfo.xml"), note("Back")).unwrap();
    assert_eq!(look(), ["Back/Moth/A lamp."], "the pictures came first");
}

#[test]
fn two_editions_here_dont_hide_a_chapter_that_isnt() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let change = shelf.begin().unwrap();
    for (n, name) in ["Chapter 1", "Chapter 1 v2", "Chapter 2"].into_iter().enumerate() {
        let path = format!("/comics/Low Tide/{name}.cbz");
        shelf.save(Path::new(&path), stamp(n as i64), &holds(&[n as u32])).unwrap();
    }
    change.commit().unwrap();
    let now = || shelf.series(&[], 9).unwrap().remove(0);
    let sleep = |name: &str, away: i64| {
        shelf.db.run("update work set away = ? where title = ?", params![away, name]).unwrap();
        let s = now();
        (s.saved, s.chapters)
    };
    assert_eq!((now().saved, now().chapters), (2, 2));
    assert_eq!(sleep("Chapter 2", 2), (1, 2), "two editions of one chapter aren't two chapters");
    assert_eq!(sleep("Chapter 1", 2), (1, 2), "the other edition is still here");
    assert_eq!(sleep("Chapter 1 v2", 1), (0, 2));
    assert_eq!(sleep("Chapter 2", 0), (1, 2));
}

#[test]
fn a_cover_can_be_any_picture_we_open() {
    let names = Picture::ALL.map(|p| format!("'{}'", p.mime())).join(", ");
    assert!(
        rows::WORK.contains(&format!("page.kind in ({names})")),
        "the shelf and the reader disagree about pictures"
    );
}
