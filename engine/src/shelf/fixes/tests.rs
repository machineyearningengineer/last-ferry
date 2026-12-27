//! Whoever has the old one gets the fixed one, on the page they were on. Nobody else can do that to them.
use super::super::{
    Away,
    tests::{Temp, holds, stamp},
};
use super::*;
use crate::shelf::Opened;
use ferry_core::{SecretKey, list};
use proptest::prelude::*;
use std::path::Path;

/// One version of a chapter, as its publisher signed it.
#[derive(Clone)]
pub(in crate::shelf) struct Made {
    raw: Vec<u8>,
    list: Release,
    pages: Vec<u32>,
}
impl Made {
    pub(in crate::shelf) fn print(&self) -> Print {
        Print::of(&self.raw)
    }
}
pub(in crate::shelf) fn made(who: u8, pages: &[u32], number: u64, replaces: Option<Print>) -> Made {
    let key = SecretKey::from_bytes([[who; 32]; 2]);
    let list = Release {
        by: key.public(),
        title: "Chapter 1".into(),
        number,
        replaces,
        note: replaces.map(|_| format!("Number {number}")),
        was: None,
        docks: vec![],
        files: holds(pages).pages.iter().map(|f| f.page()).collect(),
        about: None,
    };
    Made { raw: list::seal(&list, &key).unwrap(), list, pages: pages.into() }
}
/// Four pages. The second edition fixes page two and the third also fixes page four.
pub(in crate::shelf) fn three() -> [Made; 3] {
    let first = made(5, &[1, 2, 3, 4], 1, None);
    let root = Some(first.print());
    [first, made(5, &[1, 20, 3, 4], 2, root), made(5, &[1, 20, 3, 40], 3, root)]
}

pub(in crate::shelf) struct Reader {
    pub(in crate::shelf) shelf: Shelf,
    _t: Temp,
}
impl Reader {
    pub(in crate::shelf) fn new() -> Reader {
        let t = Temp::new();
        Reader { shelf: Shelf::open(&t.0, Path::new("/comics")).unwrap(), _t: t }
    }
    /// Another folder, on the same computer.
    pub(in crate::shelf) fn beside(&self) -> Reader {
        Reader { shelf: Shelf::open(&self._t.0, Path::new("/other")).unwrap(), _t: Temp::new() }
    }
    pub(in crate::shelf) fn with(all: &[&Made]) -> Reader {
        let reader = Reader::new();
        all.iter().for_each(|one| reader.gets(one));
        reader
    }
    pub(in crate::shelf) fn save(&self, at: &str, made: &Made, away: Option<Away>) {
        let sealed = Some(Sealed { raw: made.raw.clone(), list: made.list.clone() });
        let mut opened = Opened { sealed, away, ..holds(&made.pages) };
        if opened.away.is_some() {
            opened.pages.iter_mut().for_each(|page| page.packed = 0);
        }
        self.shelf.save(Path::new(at), stamp(1), &opened).unwrap();
        crate::sign::publish(&self.shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    }
    /// Its file, called something else for each version, as a folder that already has one would.
    pub(in crate::shelf) fn gets(&self, made: &Made) {
        self.save(&format!("/comics/Low Tide/Chapter 1 ({}).cbz", made.print()), made, None);
    }
    /// Only the list of it.
    pub(in crate::shelf) fn hears(&self, made: &Made) {
        let lands = format!("Low Tide/Chapter 1 ({}).cbz", made.print()).into();
        let away = Some(Away { lands, asleep: true, source: "somebody".into() });
        self.save(&format!("/comics/.ferry/coming/{}/list", made.print()), made, away);
    }
    pub(in crate::shelf) fn work(&self, made: &Made) -> Work {
        self.shelf.work_of(&made.print()).unwrap().unwrap()
    }
    fn reads(&self, made: &Made, page: u32) {
        self.shelf.read_to(&self.work(made), page, false).unwrap();
    }
    pub(in crate::shelf) fn marks(&self, made: &Made) -> Vec<u32> {
        self.shelf.marks_in(&self.work(made)).unwrap()
    }
    /// The one chapter, as the list shows it: what opens, and how many others there are.
    fn chapter(&self) -> (Work, usize) {
        let mut all = self.shelf.chapters_in(b"Low Tide/", &[], 9).unwrap();
        assert_eq!(all.len(), 1);
        let one = all.remove(0);
        (one.work, one.others.len())
    }
    /// What opens, on which page, whether you finished it, and which pages it says were fixed.
    fn now(&self) -> (Print, Option<u32>, bool, Vec<u32>) {
        let (work, _) = self.chapter();
        let carry_on = self.shelf.reading(9).unwrap().into_iter().map(|(_, work)| work.release).next();
        if !work.at.done {
            assert_eq!(carry_on, work.at.page.map(|_| work.release), "carrying on opens another version");
        }
        (work.release.unwrap(), work.at.page, work.at.done, work.fix.pages)
    }
}

#[test]
fn the_newest_opens_wherever_you_were() {
    let [one, two, three] = three();
    for (page, done, says) in [(None, false, vec![]), (Some(3), false, vec![2]), (Some(4), true, vec![2, 4])] {
        for all in [[&one, &two, &three], [&three, &one, &two], [&two, &three, &one]] {
            let reader = Reader::with(&[&one]);
            if let Some(page) = page {
                reader.reads(&one, page);
            }
            all.into_iter().for_each(|made| reader.gets(made));
            assert_eq!(reader.now(), (three.print(), page, done, says.clone()));
            assert_eq!(reader.chapter().1, 2, "the old ones are still there");
        }
        // Somebody who missed the one between still gets it, because each names the first.
        let reader = Reader::with(&[&one]);
        if let Some(page) = page {
            reader.reads(&one, page);
        }
        reader.gets(&three);
        assert_eq!(reader.now(), (three.print(), page, done, says));
    }
}
#[test]
fn the_older_one_can_be_missing() {
    let [one, two, three] = three();
    let reader = Reader::with(&[&two]);
    reader.reads(&two, 3);
    assert_eq!(reader.now().0, two.print());
    reader.gets(&three);
    assert_eq!(reader.now(), (three.print(), Some(3), false, vec![]), "page 4 is still ahead of you");
    assert!(reader.shelf.work_of(&one.print()).unwrap().is_none());
}
#[test]
fn a_stranger_cant_take_its_place() {
    let [one, two, _] = three();
    for claim in [made(6, &[9, 9, 9, 9], 99, Some(one.print())), made(6, &[1, 2, 3, 99], u64::MAX, Some(one.print()))] {
        let reader = Reader::with(&[&one]);
        reader.reads(&one, 3);
        reader.shelf.mark(&reader.work(&one), 2, false).unwrap();
        reader.gets(&claim);
        assert_eq!(reader.now(), (one.print(), Some(3), false, vec![]));
        assert_eq!(reader.work(&claim).at.page, None, "your place went to a stranger's version");
        assert_eq!((reader.marks(&claim), reader.chapter().1), (vec![], 1));
        // The real one still counts.
        reader.gets(&two);
        assert_eq!(reader.now(), (two.print(), Some(3), false, vec![2]));
    }
}
#[test]
fn two_fixes_of_the_same_one() {
    let [one, two, _] = three();
    let twin = made(5, &[1, 21, 3, 4], 2, Some(one.print()));
    let best = std::cmp::max(two.print(), twin.print());
    for all in [[&one, &two, &twin], [&twin, &two, &one]] {
        let reader = Reader::with(&[&one]);
        reader.reads(&one, 4);
        all.into_iter().for_each(|made| reader.gets(made));
        assert_eq!(reader.now(), (best, Some(4), true, vec![2]), "everybody has to choose the same one");
    }
}
#[test]
fn a_loop_and_a_very_long_line_end() {
    let first = made(5, &[0, 1], 1, None);
    // Nobody can name something that names them back. The nearest is two that name what isn't there, or a wrong number.
    let odd = [made(5, &[5, 1], 0, Some(first.print())), made(5, &[6, 1], u64::MAX, Some(Print::of(b"nowhere")))];
    let reader = Reader::with(&[&first, &odd[0], &odd[1]]);
    reader.reads(&first, 1);
    let line: Vec<Made> = (2..200).map(|n| made(5, &[n as u32 * 10, 1], n, Some(first.print()))).collect();
    let change = reader.shelf.begin().unwrap();
    for made in line.iter().rev() {
        let sealed = Some(Sealed { raw: made.raw.clone(), list: made.list.clone() });
        let at = format!("/comics/Low Tide/Chapter 1 ({}).cbz", made.print());
        reader.shelf.save(Path::new(&at), stamp(1), &Opened { sealed, ..holds(&made.pages) }).unwrap();
    }
    change.commit().unwrap();
    let last = line.last().unwrap();
    let work = reader.shelf.latest(reader.work(&first)).unwrap();
    assert_eq!((work.release, work.at.page), (Some(last.print()), Some(1)));
}
#[test]
fn one_that_isnt_here_yet_only_says_so() {
    let [one, two, _] = three();
    let reader = Reader::with(&[&one]);
    reader.reads(&one, 3);
    reader.hears(&two);
    assert_eq!(reader.now(), (one.print(), Some(3), false, vec![]), "it opens one that can't be read yet");
    assert_eq!(reader.chapter().0.fix.newer, Some(two.print()));
    // It takes over once it's here, wherever you've got to by then.
    reader.reads(&one, 4);
    reader.gets(&two);
    assert_eq!(reader.now(), (two.print(), Some(4), true, vec![2]));
    // If neither is here there's nothing to lose, so it's the newest.
    let reader = Reader::new();
    reader.hears(&one);
    reader.hears(&two);
    assert_eq!(reader.now().0, two.print());
}
#[test]
fn what_you_take_back_stays_taken_back() {
    let [one, two, _] = three();
    let reader = Reader::with(&[&one]);
    reader.reads(&one, 4);
    for page in [1, 2] {
        reader.shelf.mark(&reader.work(&one), page, false).unwrap();
    }
    reader.gets(&two);
    assert_eq!(reader.marks(&two), [1, 2]);
    assert_eq!(reader.shelf.marks(i64::MAX, 9).unwrap().len(), 2, "each is shown once");
    reader.shelf.mark(&reader.work(&two), 1, true).unwrap();
    reader.shelf.begin().unwrap().commit().unwrap();
    reader.gets(&one);
    assert_eq!(reader.marks(&two), [2]);
    let shown = reader.shelf.marks(i64::MAX, 9).unwrap();
    assert_eq!(shown.iter().map(|m| (m.work.release, m.page)).collect::<Vec<_>>(), [(Some(two.print()), 2)]);
    reader.shelf.unread(&reader.work(&two)).unwrap();
    reader.gets(&one);
    assert_eq!(reader.now(), (two.print(), None, false, vec![]));
}
#[test]
fn it_stops_saying_so_once_youve_been_there() {
    let [one, two, three] = three();
    let reader = Reader::with(&[&one]);
    reader.reads(&one, 4);
    reader.gets(&two);
    assert_eq!(reader.now().3, [2]);
    reader.reads(&two, 2);
    assert_eq!(reader.now(), (two.print(), Some(2), true, vec![]));
    // Going back to look at the old one isn't news.
    reader.reads(&one, 4);
    assert_eq!(reader.now().3, [0; 0]);
    reader.gets(&three);
    assert_eq!(reader.now().3, [4], "only what's new since");
}
#[test]
fn devices_agree_whatever_order_they_hear() {
    let [one, two, _] = three();
    let swap = |from: &Reader, to: &Reader| to.shelf.hear(&from.shelf.facts().unwrap()).unwrap();
    // The phone hasn't got the fix yet. You read there, and the Mac has both.
    let (phone, mac) = (Reader::with(&[&one]), Reader::with(&[&one, &two]));
    phone.reads(&one, 4);
    phone.shelf.mark(&phone.work(&one), 1, false).unwrap();
    swap(&phone, &mac);
    assert_eq!(mac.now(), (two.print(), Some(4), true, vec![2]));
    assert_eq!(mac.marks(&two), [1]);
    // The phone hears of your place before it has the chapter, or after.
    swap(&mac, &phone);
    phone.gets(&two);
    let late = Reader::with(&[&one, &two]);
    swap(&mac, &late);
    assert_eq!((phone.now(), late.now()), (mac.now(), mac.now()));
    swap(&phone, &mac);
    swap(&mac, &phone);
    assert_eq!(phone.shelf.facts().unwrap(), mac.shelf.facts().unwrap());
    // Reading it on one stops the other saying so.
    phone.reads(&two, 4);
    swap(&phone, &mac);
    assert_eq!(mac.now(), (two.print(), Some(4), true, vec![]));
}
#[test]
fn one_thats_in_no_folder_is_fixed_too() {
    let [one, two, _] = three();
    let reader = Reader::new();
    reader.save("/comics/One.cbz", &one, None);
    reader.reads(&one, 3);
    reader.save("/comics/One (2).cbz", &two, None);
    reader.save("/comics/Other.cbz", &made(6, &[1, 2, 3], 9, Some(one.print())), None);
    let series = reader.shelf.series(&[], 9).unwrap();
    assert_eq!(series.iter().map(|s| (s.works, s.first)).collect::<Vec<_>>()[0], (2, Some(two.print())));
    assert_eq!(series.len(), 2, "a stranger's is something else");
    assert_eq!(reader.shelf.reading(9).unwrap()[0].1.release, Some(two.print()));
}

fn prints(pages: &[u8]) -> Vec<Print> {
    pages.iter().map(|n| Print::of(&[*n])).collect()
}
#[test]
fn a_page_goes_where_you_would_look_for_it() {
    let goes = |old: &[u8], new: &[u8]| moved(&prints(old), &prints(new));
    assert_eq!(goes(&[1, 2, 3], &[1, 9, 3]), [Some(0), Some(1), Some(2)], "one was redrawn");
    assert_eq!(goes(&[1, 2, 3], &[9, 1, 2, 3]), [Some(1), Some(2), Some(3)], "one was put in");
    assert_eq!(goes(&[1, 2, 3], &[1, 3]), [Some(0), None, Some(1)], "one was taken out");
    assert_eq!(goes(&[1, 2, 3], &[8, 1, 9, 3]), [Some(1), Some(2), Some(3)], "both at once");
}
proptest! {
    #[test]
    fn pages_never_share_a_place(old in prop::collection::vec(0u8..12, 0..30), new in prop::collection::vec(0u8..12, 0..30)) {
        let (old, new) = (prints(&old), prints(&new));
        let map = moved(&old, &new);
        prop_assert_eq!(map.len(), old.len());
        let to: Vec<usize> = map.iter().flatten().copied().collect();
        prop_assert_eq!(to.iter().collect::<BTreeSet<_>>().len(), to.len());
        prop_assert!(to.iter().all(|to| *to < new.len()));
        for (n, to) in map.iter().enumerate() {
            prop_assert!(new.get(n) != Some(&old[n]) || *to == Some(n), "one that didn't move was moved");
        }
        prop_assert_eq!(moved(&old, &old), (0..old.len()).map(Some).collect::<Vec<_>>());
    }
}

#[test]
fn your_corrections_outlive_the_publishers_fix() {
    let [one, two, _] = three();
    let reader = Reader::with(&[&one]);
    let same = reader.work(&one).same().unwrap();
    let change = reader.shelf.begin().unwrap();
    reader.shelf.say(same.as_bytes(), "retitle", "Storm").unwrap();
    reader.shelf.say(same.as_bytes(), "renumber", "6.5").unwrap();
    change.commit().unwrap();
    reader.gets(&two);
    let latest = reader.work(&two);
    assert_eq!(latest.name, "Storm");
    assert_eq!(latest.label, "Chapter 6.5");
    assert_eq!(reader.chapter().0.release, Some(two.print()));
}
