use super::super::tests::{Temp, holds, stamp};
use super::*;
use crate::{
    about::{About, Kind},
    shelf::Opened,
};
use ferry_core::SecretKey;
use proptest::prelude::*;
use std::path::Path;

fn look(shelf: &Shelf) {
    crate::sign::publish(shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
}
fn put(shelf: &Shelf, name: &str, pages: &[u32]) {
    shelf.save(Path::new(&format!("/comics/{name}.cbz")), stamp(1), &holds(pages)).unwrap();
}
/// Each chapter as "label/maker+others", with how many are missing before it.
fn all(shelf: &Shelf, series: &str) -> Vec<(String, u32)> {
    let one = |c: Chapter| (format!("{}/{}+{}", c.work.label, c.work.maker, c.others.len()), c.missing);
    shelf.chapters_in(format!("{series}/").as_bytes(), &[], 99).unwrap().into_iter().map(one).collect()
}
#[test]
fn a_story_never_turns_round_half_way() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let mut print = 0;
    let mut put = |name: &str, tall: u32, about: About| {
        let mut one = holds(&[print, print + 1]);
        print += 2;
        one.pages.iter_mut().for_each(|p| p.size.tall = tall);
        shelf.save(Path::new(&format!("/comics/{name}.cbz")), stamp(1), &Opened { about: Some(about), ..one }).unwrap();
    };
    let nothing = About::default;
    let tag = |tag: &str| About { names: [(Kind::Tag, tag.to_string())].into(), ..nothing() };
    put("Said Once/Ch.1", 1200, About { leftward: true, ..nothing() });
    put("Said Once/Ch.2", 1200, nothing());
    put("Raw/Ch.1", 1200, About { lang: "ja".into(), ..nothing() });
    put("Raw/Ch.1 [Ann] [en]", 1200, nothing());
    put("Tall/Ch.1", 9000, nothing());
    put("Tall/Ch.2", 9000, nothing());
    put("Tall/Notice", 1200, nothing());
    put("Sliced/Ch.1", 1200, tag("Long-Strip"));
    put("Plain/Ch.1", 1200, tag("Strip club of the sea"));
    put("Korean/Ch.1", 1200, About { lang: "ko".into(), ..nothing() });
    look(&shelf);
    let leans: Vec<_> =
        shelf.series(&[], 9).unwrap().into_iter().map(|s| (shelf.leans(&s).unwrap(), s.title)).collect();
    let way = |title: &str| leans.iter().find(|(_, t)| t == title).unwrap().0;
    assert_eq!(
        ["Said Once", "Raw", "Tall", "Sliced", "Plain", "Korean"].map(way),
        [Some(Way::Rtl), Some(Way::Rtl), Some(Way::Down), Some(Way::Down), None, None]
    );
    // What each chapter opens as.
    let opens: Vec<_> = shelf
        .works(&[], 99)
        .unwrap()
        .iter()
        .map(|w| {
            (
                w.series.clone().unwrap(),
                crate::reading::chapter(&shelf, w).unwrap()["way"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    for (series, count, want) in [
        ("Said Once", 2, "rtl"),
        ("Raw", 2, "rtl"),
        ("Tall", 3, "down"),
        ("Sliced", 1, "down"),
        ("Plain", 1, "ltr"),
        ("Korean", 1, "ltr"),
    ] {
        let ways: Vec<_> = opens.iter().filter(|(s, _)| s == series).map(|(_, w)| w.as_str()).collect();
        assert_eq!(ways, vec![want; count], "{series}: {opens:?}");
    }
    let all = shelf.series(&[], 9).unwrap();
    let tall = all.iter().find(|s| s.title == "Tall").unwrap();
    shelf.turn(tall, Some(Way::Ltr)).unwrap();
    for work in shelf.works(&[], 99).unwrap().iter().filter(|w| w.series.as_deref() == Some("Tall")) {
        let strip = crate::reading::chapter(&shelf, work).unwrap()["pages"][0]["tall"] == 9000;
        let way = crate::reading::chapter(&shelf, work).unwrap()["way"].clone();
        assert_eq!(
            way,
            if strip { "down" } else { "ltr" },
            "your choice comes first, but never shrinks a strip to a sliver"
        );
    }
    // Reading it as a strip doesn't change which way is on.
    let said = all.iter().find(|s| s.title == "Said Once").unwrap();
    let work = shelf.works(&[], 99).unwrap().into_iter().find(|w| w.series.as_deref() == Some("Said Once")).unwrap();
    for (chosen, way, left) in [
        (None, "rtl", true),
        (Some(Way::Down), "down", true),
        (Some(Way::Ltr), "ltr", false),
        (Some(Way::Rtl), "rtl", true),
    ] {
        shelf.turn(said, chosen).unwrap();
        let open = crate::reading::chapter(&shelf, &work).unwrap();
        assert_eq!((&open["way"], &open["leftward"]), (&way.into(), &left.into()));
    }
}
#[test]
fn gaps_close_as_chapters_arrive() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    for (number, missing) in [(1, 0), (4, 2), (6, 3), (2, 2), (5, 1), (3, 0)] {
        put(&shelf, &format!("Night Garden/Chapter {number}"), &[number]);
        look(&shelf);
        let series = shelf.series(&[], 1).unwrap().remove(0);
        let row = crate::answers::one_series(&series, &[]);
        assert_eq!(row["missing"], missing);
        assert_eq!(series.saved, series.chapters);
    }
}
#[test]
fn it_opens_the_edition_you_would() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    for (i, name) in [
        "Moth_Ch.1",
        "Zed_Ch.1",
        "Moth_Ch.2",
        "Zed_Ch.2",
        "Chapter 2 [Ann] [es]",
        "Zed_Ch.3",
        "Chapter 3 [Ann] [es]",
        "Moth_Ch.6",
        "Zed_Ch.6",
        "Zed_Ch.6v2",
    ]
    .iter()
    .enumerate()
    {
        put(&shelf, &format!("Night Garden/{name}"), &[i as u32 * 2, i as u32 * 2 + 1]);
    }
    look(&shelf);
    let list = || all(&shelf, "Night Garden");
    let want = |rows: [(&str, u32); 4]| rows.map(|(s, n)| (s.to_string(), n)).to_vec();
    assert_eq!(
        list(),
        want([("Chapter 1/Moth+1", 0), ("Chapter 2/Moth+2", 0), ("Chapter 3/Zed+1", 0), ("Chapter 6/Zed+2", 2)])
    );
    let series = shelf.series(&[], 9).unwrap().remove(0);
    assert_eq!(
        (series.works, series.chapters, shelf.makers(&series).unwrap()),
        (10, 4, ["Ann", "Moth", "Zed"].map(String::from).to_vec())
    );

    assert_eq!(series.missing, 2, "a gap counts once across editions");
    let find = |maker: &str, n: u32| {
        shelf.works(&[], 99).unwrap().into_iter().find(|w| w.maker == maker && w.number == Some(n * 1000)).unwrap()
    };
    let next = |w: &Work| shelf.beside(w).unwrap().1.map(|(w, missing)| (w.maker, w.revision, missing));
    // It goes on with the same people, and with somebody else where they skipped one.
    assert_eq!(next(&find("Moth", 1)), Some(("Moth".into(), 1, 0)));
    assert!(["Ann", "Zed"].contains(&&*next(&find("Moth", 2)).unwrap().0));
    assert_eq!(next(&find("Zed", 3)), Some(("Zed".into(), 2, 2)), "their second try is better than their first");
    // Reading one edition reads the chapter, and the list follows whoever you read last.
    shelf.read_to(&find("Zed", 1), 99, false).unwrap();
    assert_eq!(list().iter().map(|(s, _)| &s[10..13]).collect::<Vec<_>>(), ["Zed", "Zed", "Zed", "Zed"]);
    let now =
        |s: &Shelf| s.reading(9).unwrap().into_iter().map(|(s, w)| (s.done, w.label, w.maker)).collect::<Vec<_>>();
    assert_eq!(now(&shelf), [(1, "Chapter 2".into(), "Zed".into())]);
    shelf.stay(&series, Some("Moth")).unwrap();
    assert_eq!(now(&shelf), [(1, "Chapter 2".into(), "Moth".into())]);
    // One you're in the middle of still comes first.
    shelf.read_to(&find("Zed", 2), 1, false).unwrap();
    assert_eq!(now(&shelf), [(1, "Chapter 2".into(), "Zed".into())]);
    shelf.stay(&series, None).unwrap();
    shelf.unread(&find("Moth", 1)).unwrap();
    assert_eq!(shelf.series(&[], 9).unwrap()[0].done, 0, "unreading a chapter unreads every edition of it");
}
#[test]
fn it_never_changes_language_by_itself() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    for (i, name) in ["1 [en]", "1 [es]", "2 [es]", "3 [es]", "4 [en]", "4 [es]", "5 [es]", "6"].iter().enumerate() {
        put(&shelf, &format!("Night Garden/{name}"), &[i as u32]);
    }
    look(&shelf);
    let find = |title: &str| shelf.works(&[], 99).unwrap().into_iter().find(|w| w.title == title).unwrap();
    let beside = |title: &str| {
        let (before, after) = shelf.beside(&find(title)).unwrap();
        (before.map(|w| w.title), after.map(|(w, missing)| (w.title, missing)))
    };
    let s = |s: &str| Some(s.to_string());
    assert_eq!(beside("1 [en]"), (None, Some(("4 [en]".into(), 2))));
    assert_eq!(beside("4 [en]"), (s("1 [en]"), Some(("6".into(), 1))), "nobody said what language that is");
    assert_eq!(beside("5 [es]"), (s("4 [es]"), Some(("6".into(), 0))));
    assert_eq!(beside("6").1, None);
}
#[test]
fn a_new_name_never_changes_what_opens() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    let add = |name: &str, page: u32| {
        put(&shelf, &format!("Night Garden/{name}"), &[page]);
        look(&shelf);
    };
    add("Vol.1 Ch.2 [Ann]", 1);
    add("Ch.2 [Ben]", 2);
    shelf.forget(Path::new("/comics/Night Garden/Vol.1 Ch.2 [Ann].cbz")).unwrap();
    look(&shelf);
    // The same pages under a new name, and then under another one too.
    add("Ch.2 [Ann]", 1);
    add("Vol.2 Ch.2 [Ann]", 1);
    assert_eq!(all(&shelf, "Night Garden"), [("Chapter 2/Ann+1".into(), 0)]);
}
#[test]
fn a_folder_for_each_volume_is_one_series() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    for (i, name) in ["Volume 2/Chapter 1", "Volume 1/Chapter 1", "Volume 1/Chapter 2"].iter().enumerate() {
        put(&shelf, &format!("Night Garden/{name}"), &[i as u32]);
    }
    look(&shelf);
    let series = shelf.series(&[], 9).unwrap();
    assert_eq!(series.iter().map(|s| (s.title.as_str(), s.chapters)).collect::<Vec<_>>(), [("Night Garden", 3)]);
    let titles: Vec<_> = shelf.works(&[], 9).unwrap().into_iter().map(|w| w.title).collect();
    assert_eq!(
        titles,
        ["Volume 1 Chapter 1", "Volume 1 Chapter 2", "Volume 2 Chapter 1"],
        "so a copy keeps the volume"
    );
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    /// However files came and went, the chapters are what a fresh look would find.
    #[test]
    fn chapters_are_what_the_files_say(steps in prop::collection::vec((0..3u32, 1..5u32, 0..3u8, any::<bool>()), 1..30)) {
        let (a, b) = (Temp::new(), Temp::new());
        let shelf = Shelf::open(&a.0, Path::new("/comics")).unwrap();
        let mut real = BTreeMap::new();
        for (volume, n, maker, keep) in steps {
            let volume = if volume == 0 { String::new() } else { format!("Vol.{volume} ") };
            let (name, pages) = (format!("Night Garden/{volume}Ch.{n} [Maker {maker}]"), [n * 10 + u32::from(maker) * 100]);
            if keep {
                put(&shelf, &name, &pages);
                real.insert(name, pages);
            } else {
                shelf.forget(Path::new(&format!("/comics/{name}.cbz"))).unwrap();
                real.remove(&name);
            }
            look(&shelf);
        }
        let fresh = Shelf::open(&b.0, Path::new("/comics")).unwrap();
        real.iter().for_each(|(name, pages)| put(&fresh, name, pages));
        look(&fresh);
        prop_assert_eq!(all(&shelf, "Night Garden"), all(&fresh, "Night Garden"));
        let titles = |s: &Shelf| s.works(&[], 99).unwrap().into_iter().map(|w| w.title).collect::<Vec<_>>();
        prop_assert_eq!(titles(&shelf), titles(&fresh));
    }
}
