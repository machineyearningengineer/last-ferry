use super::*;
use proptest::prelude::*;

fn says(name: &str) -> (Option<String>, Option<String>, String) {
    let told = read(name, Some("Night Garden"), None);
    (told.volume.map(shown), told.number.map(shown), told.label)
}
#[test]
fn names_people_really_use() {
    let table = [
        ("Chapter 1", "", "1"),
        ("Night Garden Vol.1 Ch.4: Salt", "1", "4"),
        ("Night Garden Vol. 1 Ch. 4.1", "1", "4.1"),
        ("Night_Garden_v02_c005", "2", "5"),
        ("Night Garden - c012 (v03) [Paper Lantern]", "3", "12"),
        ("Night Garden 028 Vol. 2", "2", "28"),
        ("Night Garden 007", "", "7"),
        ("Night Garden 19a", "", "19.1"),
        ("Night Garden 011v2: Assembly", "", "11"),
        ("Chapter 5 v2", "", "5"),
        ("Night Garden[Season 001] Ep. 007", "1", "7"),
        ("S3 - Chapter 20", "3", "20"),
        ("S03E05", "3", "5"),
        ("Night Garden #12", "", "12"),
        ("Night Garden 001 (2020) (Digital) (Somebody)", "", "1"),
        ("Chapter 12 Part 3", "", "12.3"),
        ("Chapter 1.5 Part II", "", "1.52"),
        ("Chapter 5 Extra", "", "5.9"),
        ("第3巻 第12話", "3", "12"),
        ("12화", "", "12"),
        ("Глава 8", "", "8"),
        ("Volume 3", "3", ""),
        ("Prologue", "", "0"),
        ("The 1st Night", "", "1"),
        ("Low Tide", "", ""),
        ("Paper Lantern_Ch.110", "", "110"),
        ("Night Garden", "", ""),
    ];
    for (name, volume, number) in table {
        let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let (v, n, _) = says(name);
        assert_eq!((v, n), (some(volume), some(number)), "{name}");
    }
}
#[test]
fn it_says_who_made_it_and_what_to_show() {
    let all = |name: &str| {
        let t = read(name, Some("Night Garden"), None);
        (t.label, t.name, t.maker, t.lang, t.revision)
    };
    let want =
        |label: &str, name: &str, maker: &str, lang: &str, n| (label.into(), name.into(), maker.into(), lang.into(), n);
    assert_eq!(
        all("Chapter 110 - The Return [Paper Lantern]"),
        want("Chapter 110", "The Return", "Paper Lantern", "", 1)
    );
    assert_eq!(all("Paper Lantern_Ch.110"), want("Chapter 110", "", "Paper Lantern", "", 1));
    assert_eq!(all("Night_Garden_Ch.110"), want("Chapter 110", "", "", "", 1));
    assert_eq!(all("[Moth] Night Garden 5v3 [pt-BR]"), want("Chapter 5", "", "Moth", "pt-br", 3));
    assert_eq!(all("Night Garden 001 (2020) (Digital) (Moth)"), want("Chapter 1", "", "Moth", "", 1));
    assert_eq!(all("Chapter 3 (Low Tide)"), want("Chapter 3", "(Low Tide)", "", "", 1));
    assert_eq!(all("Side Story 3"), want("Side Story 3", "", "", "", 1));
    assert_eq!(all("Night Garden #7"), want("Issue 7", "", "", "", 1));
    let alone = read("Akira 3 [en]", None, None);
    assert_eq!((alone.label.as_str(), alone.number, alone.lang.as_str()), ("Akira 3 [en]", None, "en"));
    assert!(["Volume 3", "vol. 03", "v1", "Season 2", "第3巻"].iter().all(|n| volume(n)));
    assert!(["Volume", "Night Garden", "Volume 3 Extras", "Chapter 3", "3", ""].iter().all(|n| !volume(n)));
}
#[test]
fn what_it_says_about_itself_wins() {
    let about = About {
        number: "12.5".into(),
        title: "Ch.12.5 - Salt".into(),
        maker: "Moth".into(),
        volume: Some(2),
        ..About::default()
    };
    let t = read("scan_final", Some("Night Garden"), Some(&about));
    assert_eq!(
        (t.volume, t.number, &*t.label, &*t.name, &*t.maker, &*t.front),
        (Some(2000), Some(12_500), "Chapter 12.5", "Salt", "Moth", "")
    );
    let other = About { number: "1".into(), series: vec!["Low Tide".into()], ..About::default() };
    let pair =
        [read("Chapter 1", Some("Night Garden"), Some(&other)), read("Chapter 1 [Moth]", Some("Night Garden"), None)];
    assert_ne!(arrange(&pair)[0].key, arrange(&pair)[1].key, "a different series is a different chapter 1");
}

/// The names in order, with the versions of each chapter together.
fn listed(names: &[&str]) -> Vec<Vec<String>> {
    let slots = arrange(&names.iter().map(|n| read(n, Some("Night Garden"), None)).collect::<Vec<_>>());
    let mut out: BTreeMap<Vec<u8>, Vec<String>> = BTreeMap::new();
    slots.into_iter().zip(names).for_each(|(s, n)| out.entry(s.key).or_default().push(n.to_string()));
    out.into_values().collect()
}
#[test]
fn versions_are_listed_together_and_nothing_else_is() {
    let same = ["Chapter 5 [Moth]", "Paper Lantern_Ch.5", "Vol.1 Ch.5 - Salt", "Night Garden 005", "5v2 [Moth]"];
    assert_eq!(listed(&same).len(), 1);
    let not = [
        "Chapter 5",
        "Chapter 5.5",
        "Chapter 5 Extra",
        "Chapter 5 Part 2",
        "Side Story 5",
        "5 Wishes",
        "5 Kings",
        "Volume 5",
        "Low Tide",
    ];
    assert_eq!(listed(&not).len(), not.len());
    // Groups are never sorted by their names.
    assert_eq!(
        listed(&["Moth_Ch.10", "Zed_Ch.2", "Ann_Ch.11", "Moth_Ch.2"]),
        [vec!["Zed_Ch.2", "Moth_Ch.2"], vec!["Moth_Ch.10"], vec!["Ann_Ch.11"]]
    );
    // Counting starts again in each volume, so the volume matters.
    let again = ["Vol.2 Ch.1", "Vol.1 Ch.1", "Vol.1 Ch.2", "Ch.3"];
    assert_eq!(listed(&again), [["Vol.1 Ch.1"], ["Vol.1 Ch.2"], ["Vol.2 Ch.1"], ["Ch.3"]]);
    let missing = |names: &[&str]| {
        arrange(&names.iter().map(|n| read(n, Some(""), None)).collect::<Vec<_>>())
            .iter()
            .map(|s| s.missing)
            .collect::<Vec<_>>()
    };
    assert_eq!(missing(&["Ch.9", "Ch.4", "Ch.5.5", "Ch.4 [Moth]", "Ch.2021"]), [3, 0, 0, 0, 0]);
}
proptest! {
    #[test]
    fn any_name_is_fine(name in "(\\PC|[0-9]|[\\[\\]()_.#-]|ch|vol|v|第|話){0,24}", series in "\\PC{0,6}") {
        let told = read(&name, Some(&series), None);
        arrange(&[told.clone(), read(&name, None, None), told]);
    }
    /// However a chapter is written, it's the same chapter.
    #[test]
    fn every_way_to_write_a_number_is_the_same(whole in 0..2000u32, tenth in 0..10u32, zeros in 0..3usize) {
        let n = if tenth == 0 { format!("{}{whole}", "0".repeat(zeros)) } else { format!("{}{whole}.{tenth}", "0".repeat(zeros)) };
        for way in ["Chapter {}", "Ch.{}", "ch {} [Moth]", "Night Garden {}", "Moth_Chapter {}", "Vol.2 Ch.{} - Salt", "c{} (v02)", "[en] Episode {}", "#{}"] {
            let told = read(&way.replace("{}", &n), Some("Night Garden"), None);
            prop_assert_eq!((told.number, &*told.front, &*told.only), (Some(whole * 1000 + tenth * 100), "", ""), "{}", way);
        }
    }
    /// The order files are found in changes nothing, and chapters go up.
    #[test]
    fn order_is_the_same_whoever_looks(mut all in prop::collection::vec((prop::option::of(1..4u32), 1..30u32, 0..3u8), 1..20), turn in 0..20usize) {
        let name = |(v, n, maker): &(Option<u32>, u32, u8)| format!("{}Ch.{n} [Team {maker}]", v.map(|v| format!("Vol.{v} ")).unwrap_or_default());
        let told = |all: &[(Option<u32>, u32, u8)]| arrange(&all.iter().map(|x| read(&name(x), Some(""), None)).collect::<Vec<_>>());
        let one: BTreeMap<String, Slot> = all.iter().map(name).zip(told(&all)).collect();
        let by = turn % all.len();
        all.rotate_left(by);
        let two: BTreeMap<String, Slot> = all.iter().map(name).zip(told(&all)).collect();
        prop_assert_eq!(&one, &two);
        for (a, x) in all.iter().zip(told(&all)) {
            for (b, y) in all.iter().zip(told(&all)) {
                if a.0 == b.0 { prop_assert_eq!(a.1.cmp(&b.1), x.key.cmp(&y.key)); }
                if x.key == y.key { prop_assert_eq!(a.1, b.1); }
            }
        }
    }
}

#[test]
fn a_file_says_which_series_it_is_from() {
    for (title, series) in [
        ("Paper Boat 40 - Chapter 2", "Paper Boat 40"),
        ("Harbour Lights v02 #7 [Moth]", "Harbour Lights"),
        ("Harbour_Lights_012 (2024) (Digital)", "Harbour Lights"),
        ("港の灯 第3話", "港の灯"),
        ("A Small Book", "A Small Book"),
        ("12", "12"),
    ] {
        assert_eq!(of_which(title), series);
    }
}
