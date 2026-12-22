//! A shelf with thousands of works answers as quickly as a small one. `db.rs` stops any question that reads more than it
//! returns, so running each one here is the test.
use super::*;
use crate::{
    about::{About, Kind},
    scan,
};
use ferry_core::{Picture, SecretKey, picture::Size};
use proptest::prelude::*;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Temp {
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
fn stamp(n: i64) -> Stamp {
    Stamp { size: n, changed: n, touched: n, inode: n }
}
fn holds(pages: &[u32]) -> Opened {
    let size = Size { wide: 800, tall: 1200 };
    let page = |n: &u32| Found {
        name: format!("{n}.png"),
        print: Print::of(&n.to_le_bytes()),
        picture: Picture::Png,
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
    shelf.begin().unwrap();
    for n in 0..3000u32 {
        let path = format!("/comics/Series {}/Chapter {}.cbz", n / 50, n % 50);
        shelf.save(Path::new(&path), stamp(n.into()), &holds(&[n * 2, n * 2 + 1, 1_000_000])).unwrap();
    }
    shelf.set("known", "1").unwrap();
    for n in 0..500u32 {
        shelf.save(Path::new(&format!("/comics/Loose/{n}.png")), stamp(1), &holds(&[n])).unwrap();
    }
    shelf.commit().unwrap();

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
    assert_eq!(shelf.series(&some[2].spot, 1).unwrap()[0].title, "Series 2");
    let inside = shelf.works_in(&some[2].place, &[], 5).unwrap();
    assert_eq!(
        inside.iter().map(|w| w.title.as_str()).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4].map(|n| format!("Chapter {n}"))
    );
    assert_eq!(shelf.works_in(&some[2].place, &inside[4].spot, 100).unwrap().len(), 45);
    assert_eq!(shelf.series_with(&[inside[0].id]).unwrap(), [some[2].id]);
    assert_eq!(shelf.places(&Print::of(&7u32.to_le_bytes())).unwrap().len(), 2);
    assert_eq!(shelf.pages(Path::new("/comics/Series 0/Chapter 1.cbz")).unwrap().len(), 3);

    let key = SecretKey::from_bytes(&[1; 32]);
    crate::share::publish(&shelf, &key, "Big").unwrap();
    let first = shelf.own("library").unwrap();
    crate::share::publish(&shelf, &key, "Big").unwrap();
    assert_eq!(shelf.own("library").unwrap(), first, "nothing changed, so nothing should be signed again");
    assert_eq!(shelf.items().unwrap().len(), 3001);
    let print = shelf.items().unwrap()[0].release;
    assert!(shelf.release(&print).unwrap().is_some());

    let same = Path::new("/comics/Series 0/Chapter 0.cbz");
    shelf.save(same, stamp(9), &holds(&[0, 1, 1_000_000])).unwrap();
    assert!(shelf.unsigned(1).unwrap().is_empty(), "looking again at the same pages took back their list");

    shelf.forget(Path::new("/comics/Series 0/Chapter 1.cbz")).unwrap();
    let news = shelf.news(0, 10).unwrap();
    assert_eq!(news.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(), ["work.added", "work.removed"]);
    assert_eq!(shelf.total().unwrap().works, 3000);
    assert!(shelf.troubles().unwrap().is_empty() && shelf.stamps().unwrap().len() == 3499);
    crate::share::publish(&shelf, &key, "Big").unwrap();
    assert_ne!(shelf.own("library").unwrap(), first);
}

#[test]
fn anything_a_comic_says_about_itself_finds_it() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let says = |names: &[(Kind, &str)]| About {
        names: names.iter().map(|(k, n)| (*k, n.to_string())).collect(),
        leftward: true,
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
