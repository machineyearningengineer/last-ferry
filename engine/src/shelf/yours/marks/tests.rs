//! A star stays where it was put, on every device and in every version, until you take it off.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use crate::shelf::fixes::tests::{Reader, three};

fn all(reader: &Reader) -> Vec<(Option<ferry_core::Print>, u32)> {
    reader.shelf.marks(i64::MAX, 9).unwrap().iter().map(|m| (m.work.release, m.page)).collect()
}

#[test]
fn a_starred_chapter_and_page_are_in_one_list_and_follow_a_fix() {
    let [one, two, _] = three();
    let reader = Reader::with(&[&one]);
    reader.shelf.mark(&reader.work(&one), 3, false).unwrap();
    reader.shelf.mark(&reader.work(&one), 0, false).unwrap();
    assert_eq!(all(&reader), [(Some(one.print()), 0), (Some(one.print()), 3)], "the latest is first");
    reader.shelf.mark(&reader.work(&one), 0, false).unwrap();
    // One at a time, so nothing is lost between two screens of them.
    let first = reader.shelf.marks(i64::MAX, 1).unwrap().remove(0);
    let next = reader.shelf.marks(&first.cursor, 9).unwrap();
    assert_eq!(next.iter().map(|m| m.page).collect::<Vec<_>>(), [3]);

    reader.gets(&two);
    assert_eq!(all(&reader), [(Some(two.print()), 0), (Some(two.print()), 3)]);
    assert!(reader.shelf.starred(&reader.work(&two)).unwrap());
    reader.shelf.mark(&reader.work(&two), 0, true).unwrap();
    reader.gets(&one);
    assert_eq!(all(&reader), [(Some(two.print()), 3)], "the old version can't put it back");
}

#[test]
fn devices_agree_about_a_star_in_any_order() {
    let [one, ..] = three();
    let (phone, mac) = (Reader::with(&[&one]), Reader::with(&[&one]));
    phone.shelf.mark(&phone.work(&one), 0, false).unwrap();
    let old = phone.shelf.facts().unwrap();
    mac.shelf.hear(&old).unwrap();
    assert_eq!(all(&mac), [(Some(one.print()), 0)]);
    mac.shelf.mark(&mac.work(&one), 0, true).unwrap();
    let new = mac.shelf.facts().unwrap();
    phone.shelf.hear(&new).unwrap();
    for shelf in [&phone.shelf, &mac.shelf] {
        shelf.hear(&old).unwrap();
        assert!(shelf.marks(i64::MAX, 9).unwrap().is_empty());
    }
    assert_eq!(phone.shelf.facts().unwrap(), mac.shelf.facts().unwrap());
}
