//! A pile is the same on every device, whatever order they hear things in.
use super::super::hidden::tests::Here;
use super::*;
use proptest::prelude::*;

const FILES: &[(&str, &[u32])] =
    &[("A/1.cbz", &[1]), ("A/2.cbz", &[2]), ("B/1.cbz", &[3]), ("C/1.cbz", &[4]), ("D/1.cbz", &[5]), ("E/1.cbz", &[6])];

impl Here {
    fn one(&self, name: &str) -> Series {
        self.shelf.series_at(format!("{name}/").as_bytes()).unwrap().unwrap()
    }
    fn goes_in(&self, id: &Id, name: &str, goes: &Goes) {
        self.shelf.put_in(id, &self.one(name), goes).unwrap();
    }
    fn off(&self, id: &Id, name: &str) {
        let part = Some(self.one(name).id);
        let number =
            self.shelf.pile(id).unwrap().unwrap().all.iter().find(|one| one.part == part).map(|one| one.number);
        assert!(self.shelf.take_off(id, number.unwrap()).unwrap());
    }
    fn made(&self, names: &[&str]) -> Id {
        let id = self.shelf.heap(None, &[("pile", "1".into())]).unwrap();
        names.iter().for_each(|name| self.goes_in(&id, name, &Goes::Along));
        id
    }
    fn inside(&self, id: &Id) -> String {
        self.shelf.pile(id).unwrap().unwrap().all.iter().map(|one| one.title.clone()).collect()
    }
    fn told_by(&self, other: &Here) {
        self.shelf.hear(&other.shelf.facts().unwrap()).unwrap();
    }
}

#[test]
fn finder_uses_only_the_dropped_paths() {
    let here = Here::new(FILES);
    let id = here.made(&["B", "C"]);
    here.put("A 2/1.cbz", &[90]);
    here.sign();
    let put = |names: &[&str]| here.shelf.file_drop(&id, &names.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(put(&["A", "missing"]).is_err());
    assert!(put(&["../D"]).is_err());
    assert_eq!(here.inside(&id), "BC");
    put(&["C", "A", "A"]).unwrap();
    assert_eq!(here.inside(&id), "BCA");
    here.shelf.heap(Some(id), &[("pile", "".into())]).unwrap();
    assert!(put(&["D"]).is_err());
    assert_eq!(here.inside(&id), "BCA");
}

#[test]
fn it_keeps_your_order() {
    let here = Here::new(FILES);
    let id = here.made(&["A", "B", "C"]);
    assert_eq!(here.inside(&id), "ABC");
    here.goes_in(&id, "C", &Goes::Before(&here.one("A")));
    here.goes_in(&id, "D", &Goes::Before(&here.one("A")));
    assert_eq!(here.inside(&id), "CDAB");
    // Putting it where it is already changes nothing.
    here.goes_in(&id, "C", &Goes::Along);
    here.goes_in(&id, "C", &Goes::Before(&here.one("C")));
    assert_eq!(here.inside(&id), "CDAB");
    here.goes_in(&id, "C", &Goes::Last);
    assert_eq!(here.inside(&id), "DABC");
    // Off, and back where it was. Without `Back` it's new, so it goes last.
    here.off(&id, "A");
    assert_eq!(here.inside(&id), "DBC");
    here.goes_in(&id, "A", &Goes::Back);
    assert_eq!(here.inside(&id), "DABC");
    here.off(&id, "A");
    here.goes_in(&id, "A", &Goes::Along);
    assert_eq!(here.inside(&id), "DBCA");
}

#[test]
fn a_comic_can_be_in_many() {
    let here = Here::new(FILES);
    let (one, two) = (here.made(&["A", "B"]), here.made(&["B", "A", "C"]));
    here.off(&one, "A");
    assert_eq!([here.inside(&one), here.inside(&two)], ["B", "BAC"]);
}

#[test]
fn only_one_you_never_named_goes_by_itself() {
    let here = Here::new(FILES);
    let (bare, named) = (here.made(&["A", "B"]), here.made(&["A", "B"]));
    here.shelf.heap(Some(named), &[("called", "Rainy days".into())]).unwrap();
    for id in [&bare, &named] {
        here.off(id, "A");
    }
    let shows = |id: &Id| here.shelf.pile(id).unwrap().unwrap().shows();
    assert_eq!([shows(&bare), shows(&named)], [false, true]);
    here.off(&named, "B");
    assert!(shows(&named), "one with a name stays, even empty");
    here.goes_in(&bare, "A", &Goes::Back);
    assert!(shows(&bare));
    assert_eq!(here.inside(&bare), "AB");
}

#[test]
fn moving_one_never_undoes_taking_it_off() {
    let (desk, phone) = (Here::new(FILES), Here::new(FILES));
    let id = desk.made(&["A", "B", "C"]);
    phone.told_by(&desk);
    desk.off(&id, "C");
    // The phone hasn't heard, and moves it later.
    phone.goes_in(&id, "B", &Goes::Last);
    phone.goes_in(&id, "C", &Goes::Before(&phone.one("A")));
    phone.told_by(&desk);
    desk.told_by(&phone);
    assert_eq!([desk.inside(&id), phone.inside(&id)], ["AB", "AB"]);
}

#[test]
fn another_device_finds_what_it_has() {
    let desk = Here::new(FILES);
    let phone = Here::new(&[("a (2020)/1.cbz", &[1]), ("B/7.cbz", &[70])]);
    let id = desk.made(&["C", "B", "A"]);
    phone.told_by(&desk);
    let pile = phone.shelf.pile(&id).unwrap().unwrap();
    // One by its chapter, whatever its folder is called. One by its name. One that isn't there keeps its name.
    let here: Vec<_> = pile.all.iter().map(|one| (one.title.as_str(), one.part.is_some())).collect();
    assert_eq!(here, [("C", false), ("B", true), ("A", true)]);
    // It finds the same one, so it isn't in there twice, and off is off.
    phone.goes_in(&id, "B", &Goes::Last);
    desk.told_by(&phone);
    assert_eq!(desk.inside(&id), "CAB");
    phone.off(&id, "B");
    phone.shelf.take_off(&id, pile.all[0].number).unwrap();
    desk.told_by(&phone);
    assert_eq!(desk.inside(&id), "A");
}

#[test]
fn a_very_worn_gap_is_spaced_out_again() {
    let here = Here::new(FILES);
    let id = here.made(&["A", "B", "C"]);
    // Each goes just before the last one that moved, over and over.
    for n in 0..1500 {
        let (one, other) = if n % 2 == 0 { ("B", "C") } else { ("C", "B") };
        here.goes_in(&id, one, &Goes::Before(&here.one(other)));
    }
    assert_eq!(here.inside(&id), "ACB");
    let sql = "select max(length(value)) from yours.fact where what = 'order'";
    assert!(here.shelf.db.one(sql, [], |r| r.get::<_, i64>(0)).unwrap().unwrap() <= order::LONG as i64);
}

#[test]
fn devices_that_heard_the_same_agree() {
    // The same two devices every time, with a new pile.
    let both = [Here::new(FILES), Here::new(FILES)];
    proptest!(ProptestConfig::with_cases(40), |(all in prop::collection::vec((0_usize..2, 0_usize..5, 0_usize..5, 0_u8..5), 1..30))| {
        let id = both[0].made(&["A", "B", "C"]);
        both[1].told_by(&both[0]);
        let names = ["A", "B", "C", "D", "E"];
        for (who, one, other, what) in all {
            let (here, inside) = (&both[who], both[who].inside(&id));
            let (one, other) = (names[one], names[other]);
            match what {
                0 if inside.contains(one) => here.off(&id, one),
                1 => here.goes_in(&id, one, &Goes::Last),
                2 if inside.contains(other) => {
                    let (others, now) = (inside.replace(one, ""), here.one(other));
                    here.goes_in(&id, one, &Goes::Before(&now));
                    // It's right there, and nothing else moved.
                    if one != other {
                        let want = others.replace(other, &format!("{one}{other}"));
                        prop_assert_eq!(here.inside(&id), want);
                    }
                }
                3 => here.goes_in(&id, one, &Goes::Back),
                _ => here.told_by(&both[1 - who]),
            }
        }
        both[0].told_by(&both[1]);
        both[1].told_by(&both[0]);
        prop_assert_eq!(both[0].inside(&id), both[1].inside(&id));
    });
}
