//! A chapter that was fixed has the same place in every version. What a script does to one version is done to the others,
//! and undo has to put all of them back.
use super::*;
use crate::shelf::{
    Way,
    fixes::tests::{Made, Reader, made, three},
};
use proptest::prelude::*;
mod bookmarks;
mod choices;

/// One thing somebody does: to which version, what, and on which page.
type Did = (usize, u8, u32);
fn does(shelf: &Shelf, made: &Made, (_, what, page): Did) {
    let work = shelf.work_of(&made.print()).unwrap().unwrap();
    match what {
        0..=2 => drop(shelf.read_to(&work, page, false).unwrap()),
        3 => drop(shelf.unread(&work).unwrap()),
        4 => shelf.mark(&work, page, false).unwrap(),
        5 => shelf.mark(&work, page, true).unwrap(),
        _ => shelf.turn(&shelf.series_of(work.id).unwrap().unwrap(), Way::read("rtl")).unwrap(),
    }
}
/// Everything somebody would see: where they are in each version, when they read it, its marks, and what's said about it.
fn sees(shelf: &Shelf, here: &[Made]) -> String {
    let mut out = vec![];
    for made in here {
        let work = shelf.work_of(&made.print()).unwrap().unwrap();
        out.push(format!("{:?} {:?} {:?}", work.at, work.seen, shelf.marks_in(&work).unwrap()));
        for work in shelf.known_in(work.chapter.unwrap(), None).unwrap() {
            out.push(format!("{:?} {:?}", work.release, work.fix.pages));
        }
    }
    let now = shelf.reading(9).unwrap().into_iter().map(|(series, work)| (series.id, work.release));
    let seen: Option<i64> = shelf.db.one("select max(seen) from series", [], |r| r.get(0)).unwrap().unwrap();
    format!("{out:?} {seen:?} {:?}", now.collect::<Vec<_>>())
}
/// The same without the times, which are new when a list is approved.
fn places(shelf: &Shelf, here: &[Made], notes: bool) -> String {
    let at = |made: &Made| {
        let work = shelf.work_of(&made.print()).unwrap().unwrap();
        let known = shelf.known_in(work.chapter.unwrap(), None).unwrap();
        let fixed = known.into_iter().find(|w| w.id == work.id).map(|w| w.fix.pages);
        (work.at, shelf.marks_in(&work).unwrap(), fixed.filter(|_| notes))
    };
    format!("{:?}", here.iter().map(at).collect::<Vec<_>>())
}
fn again(shelf: &Shelf) {
    shelf.db.run("update series set stale = 1", []).unwrap();
    shelf.settle().unwrap();
}
/// Reads it, then a script does the rest, somebody says yes, and changes their mind.
fn there_and_back(first: &[Did], with: usize, script: &[Did]) {
    let (reader, all) = (Reader::new(), three());
    let (live, here) = (&reader.shelf, &all[..with]);
    reader.gets(&all[0]);
    first.iter().filter(|d| d.0 == 0).for_each(|d| does(live, &all[0], *d));
    here[1..].iter().for_each(|made| reader.gets(made));
    first.iter().filter(|d| d.0 > 0).for_each(|d| does(live, &here[d.0 % with], *d));
    // The index follows the latest place, even after taking one back.
    let sql =
        "select count(*) from series where seen <> coalesce((select max(seen) from work where part = series.id), 0)";
    assert_eq!(live.db.one(sql, [], |r| r.get::<_, i64>(0)).unwrap(), Some(0));
    again(live);
    let was = sees(live, here);

    let home = a_home();
    let copy = live.copy_to(&home.home).unwrap();
    let before = copy.facts().unwrap();
    script.iter().for_each(|d| does(&copy, &here[d.0 % with], *d));
    let puts = copy.puts(before, live).unwrap();
    assert_eq!(sees(live, here), was, "a trial changed something");
    // Opening a page you were on already isn't on the list, so it isn't done, and what was fixed is still said.
    let notes = puts.iter().any(|p| p.what != "mark");
    let will = places(&copy, here, notes);
    if puts.is_empty() {
        return;
    }
    live.set("script", "it").unwrap();
    live.approve("it", &puts, || Ok(())).unwrap();
    assert_eq!(places(live, here, notes), will, "it isn't what was tried: {puts:?}");
    again(live);
    assert_eq!(places(live, here, notes), will);
    let (_, left) = live.put_back_all().unwrap();
    assert_eq!(left, 0, "undo left something: {puts:?}");
    assert_eq!(sees(live, here), was, "undo isn't what it was: {puts:?}");
    again(live);
    assert_eq!(sees(live, here), was, "it didn't stay as it was");
}
fn a_home() -> Away {
    let mut odd = [0; 8];
    getrandom::fill(&mut odd).unwrap();
    Away { home: std::env::temp_dir().join(format!("ferry-tried-{:016x}", u64::from_be_bytes(odd))) }
}

#[test]
fn undo_puts_every_version_back() {
    // You were on page 4 of the old one, then went back to page 2 in the fixed one. A script reads the old one.
    there_and_back(&[(0, 0, 4), (1, 0, 2)], 2, &[(0, 0, 3)]);
    // It says which page was fixed, and still does after undo.
    there_and_back(&[(0, 0, 4)], 2, &[(1, 0, 2)]);
    // The script ends on the page the fixed one was on already.
    there_and_back(&[(0, 0, 4), (1, 0, 2)], 2, &[(0, 0, 3), (1, 0, 2)]);
    // It says which page was fixed, and the script opens both.
    there_and_back(&[(0, 0, 3)], 2, &[(0, 0, 1), (1, 0, 1)]);
    // It marks a page in the old one, which marks it in the fixed one, and takes it off there.
    there_and_back(&[(0, 0, 1)], 2, &[(0, 4, 1), (1, 5, 1)]);
}
#[test]
fn what_you_remember_isnt_on_the_list() {
    let (reader, all, id) = (Reader::new(), three(), [7; 16]);
    let live = &reader.shelf;
    let is = || {
        let entries = live.entries().unwrap();
        live.about_which(&entries).unwrap().len()
    };
    reader.gets(&all[0]);
    let work = live.work_of(&all[0].print()).unwrap().unwrap();
    let (series, at) = (live.series_of(work.id).unwrap().unwrap(), live.tick().unwrap());
    live.note(&id, [("entry", 0, "comic".into()), ("title", 0, "It".into())], at).unwrap();
    live.join(&series, &id, at).unwrap();
    // The fixed version is about the same thing, and Ferry says so by itself.
    reader.gets(&all[1]);
    live.db.run("delete from yours.fact where what = 'is' and about <> ?", [work.same.unwrap()]).unwrap();
    live.db.run("update series set checked = 0", []).unwrap();
    let puts = tries(live, &all, &[(0, 0, 3), (1, 4, 2)]);
    assert!(
        !puts.is_empty() && puts.iter().all(|p| ["place", "done", "mark", "fixed"].contains(&p.what.as_str())),
        "{puts:?}"
    );
    live.set("script", "it").unwrap();
    live.approve("it", &puts, || Ok(())).unwrap();
    assert_eq!(is(), 1);
    assert_eq!(live.put_back_all().unwrap().1, 0);
    assert_eq!(is(), 1);
}
/// Tries a script on a copy, and gives what it wants to change.
fn tries(live: &Shelf, all: &[Made], script: &[Did]) -> Vec<Put> {
    let home = a_home();
    let copy = live.copy_to(&home.home).unwrap();
    let before = copy.facts().unwrap();
    script.iter().for_each(|d| does(&copy, &all[d.0], *d));
    live.set("script", "it").unwrap();
    copy.puts(before, live).unwrap()
}
fn page(shelf: &Shelf, made: &Made) -> Option<u32> {
    shelf.work_of(&made.print()).unwrap().unwrap().at.page
}
#[test]
fn a_version_that_came_since_stops_it() {
    let (reader, all) = (Reader::with(&[&three()[0]]), three());
    let live = &reader.shelf;
    does(live, &all[0], (0, 0, 3));
    let puts = tries(live, &all, &[(0, 0, 1)]);
    reader.gets(&all[1]);
    does(live, &all[1], (1, 0, 2));
    let why = live.approve("it", &puts, || Ok(())).unwrap_err().to_string();
    assert!(why.contains("change more now"), "{why}");
    assert_eq!((page(live, &all[0]), page(live, &all[1])), (Some(3), Some(2)));
}
#[test]
fn undo_leaves_a_chapter_you_read_on_in() {
    let (reader, all) = (Reader::new(), three());
    let live = &reader.shelf;
    all[..2].iter().for_each(|made| reader.gets(made));
    does(live, &all[0], (0, 0, 3));
    ahead(live);
    live.approve("it", &tries(live, &all, &[(0, 0, 1)]), || Ok(())).unwrap();
    does(live, &all[1], (1, 0, 2));
    let (back, left) = live.put_back_all().unwrap();
    assert!(back == 0 && left > 0, "{back} {left}");
    again(live);
    assert_eq!(page(live, &all[1]), Some(2));
}
#[test]
fn what_is_not_on_the_list_is_not_done() {
    let (reader, all) = (Reader::with(&[&three()[0]]), three());
    let live = &reader.shelf;
    does(live, &all[0], (0, 0, 3));
    reader.gets(&all[1]);
    let puts = tries(live, &all, &[(1, 0, 3), (1, 4, 1), (1, 6, 0)]);
    let what: BTreeSet<_> = puts.iter().map(|p| p.what.as_str()).collect();
    assert_eq!(what, BTreeSet::from(["mark", "way"]));
    let look = || {
        let work = live.work_of(&all[1].print()).unwrap().unwrap();
        let known = live.known_in(work.chapter.unwrap(), None).unwrap();
        (work.seen, known.into_iter().map(|w| w.fix.pages).collect::<Vec<_>>())
    };
    let was = look();
    assert_eq!(was.1.concat(), [2]);
    live.approve("it", &puts, || Ok(())).unwrap();
    assert_eq!(look(), was);
}
/// Another device's clock is an hour ahead, so everything here is written just after that.
fn ahead(live: &Shelf) {
    let at = live.tick().unwrap() + 3_600_000;
    live.hear(&[Fact { about: vec![7; 32], what: "place".into(), spot: 0, value: "1".into(), at }]).unwrap();
}
/// Tries it and says yes to it. Nothing changed in between, so it's always done.
fn runs(live: &Shelf, all: &[Made], script: &[Did]) {
    live.approve("it", &tries(live, all, script), || Ok(())).unwrap();
}
fn way(shelf: &Shelf, made: &Made) -> Option<Way> {
    let work = shelf.work_of(&made.print()).unwrap().unwrap();
    shelf.way(&shelf.series_of(work.id).unwrap().unwrap()).unwrap()
}
fn marks(shelf: &Shelf, made: &Made) -> Vec<u32> {
    shelf.marks_in(&shelf.work_of(&made.print()).unwrap().unwrap()).unwrap()
}
#[test]
fn undo_takes_each_thing_by_itself() {
    let (reader, all) = (Reader::with(&[&three()[0]]), three());
    let live = &reader.shelf;
    does(live, &all[0], (0, 0, 1));
    // You read on, and the way it reads is still put back.
    runs(live, &all, &[(0, 0, 2), (0, 6, 0)]);
    does(live, &all[0], (0, 0, 3));
    live.put_back_all().unwrap();
    assert_eq!((page(live, &all[0]), way(live, &all[0])), (Some(3), None));
    // And the other way round.
    runs(live, &all, &[(0, 0, 2), (0, 6, 0)]);
    let work = live.work_of(&all[0].print()).unwrap().unwrap();
    live.turn(&live.series_of(work.id).unwrap().unwrap(), Way::read("ltr")).unwrap();
    live.put_back_all().unwrap();
    assert_eq!((page(live, &all[0]), way(live, &all[0])), (Some(3), Way::read("ltr")));
}
#[test]
fn somebody_elses_edition_is_another_thing() {
    let all = [made(5, &[1, 2, 3, 4], 1, None), made(6, &[11, 12, 13, 14], 1, None)];
    let reader = Reader::with(&[&all[0], &all[1]]);
    let live = &reader.shelf;
    does(live, &all[1], (1, 0, 3));
    does(live, &all[0], (0, 0, 3));
    // Opening the other one where you were isn't on the list, so it doesn't become the one you're reading.
    let opens = || live.reading(9).unwrap()[0].1.release;
    let was = opens();
    runs(live, &all, &[(0, 0, 1), (1, 0, 3)]);
    assert_eq!(opens(), was);
    // Reading on in one doesn't stop undo in the other.
    runs(live, &all, &[(0, 3, 0)]);
    assert_eq!(page(live, &all[1]), None);
    does(live, &all[0], (0, 0, 2));
    live.put_back_all().unwrap();
    assert_eq!((page(live, &all[0]), page(live, &all[1])), (Some(2), Some(3)));
}
#[test]
fn a_bookmark_is_the_same_one_on_another_page() {
    let old = made(5, &[1, 2, 3], 1, None);
    let all = [old.clone(), made(5, &[1, 9, 2, 3], 2, Some(old.print()))];
    let reader = Reader::with(&[&all[0], &all[1]]);
    let live = &reader.shelf;
    runs(live, &all, &[(0, 4, 2), (0, 4, 3)]);
    assert_eq!(marks(live, &all[1]), [3, 4]);
    does(live, &all[1], (1, 5, 3)); // page 2 of the old one
    live.put_back_all().unwrap();
    assert_eq!((marks(live, &all[0]), marks(live, &all[1])), (vec![2], vec![]));
}
#[test]
fn what_ferry_had_still_to_do_does_not_stop_it() {
    let (reader, all) = (Reader::with(&[&three()[0], &three()[1]]), three());
    let other = reader.beside();
    other.save("/other/Low Tide/Chapter 1.cbz", &all[0], None);
    does(&reader.shelf, &all[0], (0, 0, 3));
    does(&other.shelf, &all[0], (0, 0, 3));
    runs(&reader.shelf, &all, &[(0, 4, 1)]);
    let work = other.shelf.work_of(&all[0].print()).unwrap().unwrap();
    other.shelf.keep_private(&other.shelf.series_of(work.id).unwrap().unwrap(), true).unwrap();
    runs(&reader.shelf, &all, &[(0, 0, 2)]);
}
#[test]
fn one_thing_in_two_places_or_not_here_yet() {
    let (reader, all) = (Reader::with(&[&three()[0]]), three());
    reader.save("/comics/Zed/Chapter 1.cbz", &all[0], None);
    reader.save("/comics/Zed/Chapter 1 (2).cbz", &all[1], None);
    runs(&reader.shelf, &all, &[(0, 0, 2)]);
    let old = made(5, &[1, 2, 3], 1, None);
    let all = [old.clone(), made(5, &[1, 3], 2, Some(old.print())), made(5, &[1, 2, 3], 3, Some(old.print()))];
    let reader = Reader::with(&[&all[0], &all[1]]);
    reader.hears(&all[2]);
    (1..4).for_each(|page| runs(&reader.shelf, &all, &[(0, 0, page)]));
}
#[test]
fn a_no_always_says_what_changed() {
    let (reader, all) = (Reader::with(&[&three()[0], &three()[1]]), three());
    let live = &reader.shelf;
    does(live, &all[0], (0, 0, 3));
    does(live, &all[1], (1, 0, 2));
    let puts = tries(live, &all, &[(0, 0, 3)]);
    let change = live.begin().unwrap();
    live.forget(Path::new(&format!("/comics/Low Tide/Chapter 1 ({}).cbz", all[0].print()))).unwrap();
    change.commit().unwrap();
    let why = live.approve("it", &puts, || Ok(())).unwrap_err().to_string();
    assert!(!why.ends_with(": "), "{why}");
}
/// Where you are in each, and whether you finished it.
fn at(live: &Shelf, all: &[Made]) -> Vec<(Option<u32>, bool)> {
    let one = |made: &Made| live.work_of(&made.print()).unwrap().map(|work| (work.at.page, work.at.done));
    all.iter().filter_map(one).collect()
}
/// More versions may come after you say yes, and you may read on in any of them. Undo never takes that back.
fn reads_on(first: &[Did], with: usize, slow: bool, script: &[Did], then: &[Did]) {
    let (reader, all) = (Reader::new(), three());
    let (live, only) = (&reader.shelf, |did: &Did| (did.0 % with, did.1, did.2));
    all[..with].iter().for_each(|made| reader.gets(made));
    first.iter().map(only).for_each(|d| does(live, &all[d.0], d));
    if slow {
        ahead(live);
    }
    let was = at(live, &all[..with]);
    let puts = tries(live, &all, &script.iter().map(only).collect::<Vec<_>>());
    live.approve("it", &puts, || Ok(())).unwrap();
    all[with..].iter().for_each(|made| reader.gets(made));
    // Marking a page that's marked already is nothing you did.
    let (marked, mut yours) = (|d: &Did| marks(live, &all[d.0]).contains(&d.2), vec![]);
    for d in then {
        let was = marked(d);
        does(live, &all[d.0], *d);
        yours.extend((marked(d) != was).then_some(d));
    }
    let now = at(live, &all);
    let was_marked: Vec<_> = yours.iter().map(&marked).collect();
    live.put_back_all().unwrap();
    assert_eq!(
        yours.iter().map(marked).collect::<Vec<_>>(),
        was_marked,
        "undo changed a bookmark you changed since: {puts:?}"
    );
    again(live);
    if then.iter().any(|d| d.1 < 4) {
        assert_eq!(at(live, &all), now, "undo took back what you read since: {puts:?}");
    } else {
        assert_eq!(at(live, &all[..with]), was, "undo left something: {puts:?}");
    }
}
fn did() -> impl Strategy<Value = Vec<Did>> {
    proptest::collection::vec((0..3usize, 0..6u8, 1..5u32), 1..6)
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn undo_puts_everything_back(first in did(), with in 2..4usize, script in did()) {
        there_and_back(&first, with, &script);
    }
    #[test]
    fn undo_never_takes_back_what_you_did_since(
        first in did(), with in 1..4usize, slow: bool, script in did(), then in did()
    ) {
        reads_on(&first, with, slow, &script, &then);
    }
}
