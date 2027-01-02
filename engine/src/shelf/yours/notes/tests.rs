//! What you wrote on a page stays whole and stays yours, on every device and in every version.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::{JOT, JOTTED};
use crate::shelf::{
    Fact,
    fixes::tests::{Reader, three},
};

fn all(reader: &Reader) -> Vec<(Option<ferry_core::Print>, u32, String)> {
    reader
        .shelf
        .jots("", 99, None, |_, _, _| true)
        .unwrap()
        .into_iter()
        .map(|f| (f.work.release, f.note.page, f.note.body))
        .collect()
}

#[test]
fn a_long_note_comes_back_whole_and_leaves_nothing_when_it_goes() {
    let [one, ..] = three();
    let reader = Reader::with(&[&one]);
    let work = reader.work(&one);
    let long = "海 and a lamp. ".repeat(400);
    let id = reader.shelf.jot(&work, 2, None, Some(&long)).unwrap();
    assert_eq!(all(&reader), [(Some(one.print()), 2, long)]);
    // It stays on its page, whatever page you're on when you change it.
    assert_eq!(reader.shelf.jot(&work, 3, Some(id), Some("short")).unwrap(), id);
    assert_eq!(all(&reader), [(Some(one.print()), 2, "short".into())]);
    reader.shelf.jot(&work, 2, Some(id), None).unwrap();
    assert!(all(&reader).is_empty());
    let left = reader.shelf.facts().unwrap();
    assert!(
        left.iter().filter(|f| [JOT, JOTTED].contains(&f.what.as_str())).all(|f| f.value.is_empty()),
        "words were left behind"
    );
    assert!(reader.shelf.jot(&work, 2, Some(id), Some("again")).is_err());
    assert!(reader.shelf.jot(&work, 2, None, Some(&"x".repeat(200_000))).is_err());
}

#[test]
fn two_devices_that_change_one_note_never_mix_their_words() {
    let [one, ..] = three();
    let (phone, mac) = (Reader::with(&[&one]), Reader::with(&[&one]));
    let id = phone.shelf.jot(&phone.work(&one), 1, None, Some("first")).unwrap();
    mac.shelf.hear(&phone.shelf.facts().unwrap()).unwrap();
    let (a, b) = ("phone ".repeat(300), "mac ".repeat(500));
    phone.shelf.jot(&phone.work(&one), 1, Some(id), Some(&a)).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    mac.shelf.jot(&mac.work(&one), 1, Some(id), Some(&b)).unwrap();
    let (theirs, ours) = (phone.shelf.facts().unwrap(), mac.shelf.facts().unwrap());
    // One hears it backwards. Halfway through, a note is whole or it isn't there.
    for fact in ours.iter().rev() {
        phone.shelf.hear(std::slice::from_ref(fact)).unwrap();
        assert!(all(&phone).iter().all(|(.., body)| *body == a || *body == b));
    }
    mac.shelf.hear(&theirs).unwrap();
    assert_eq!(all(&phone), [(Some(one.print()), 1, b)]);
    assert_eq!(phone.shelf.facts().unwrap(), mac.shelf.facts().unwrap());
}

#[test]
fn a_note_follows_its_page_into_a_fix_and_stays_gone() {
    let [one, two, _] = three();
    let reader = Reader::with(&[&one]);
    let (kept, gone) = (
        reader.shelf.jot(&reader.work(&one), 3, None, Some("kept")).unwrap(),
        reader.shelf.jot(&reader.work(&one), 1, None, Some("gone")).unwrap(),
    );
    reader.gets(&two);
    assert_eq!(all(&reader), [(Some(two.print()), 1, "gone".into()), (Some(two.print()), 3, "kept".into())]);
    reader.shelf.jot(&reader.work(&two), 1, Some(gone), None).unwrap();
    reader.shelf.jot(&reader.work(&two), 3, Some(kept), Some("changed")).unwrap();
    reader.gets(&one);
    assert_eq!(all(&reader), [(Some(two.print()), 3, "changed".into())], "the old version can't put it back");
}

#[test]
fn a_list_of_notes_goes_on_where_it_stopped() {
    let [one, ..] = three();
    let reader = Reader::with(&[&one]);
    for n in 0..5 {
        reader.shelf.jot(&reader.work(&one), 1, None, Some(&n.to_string())).unwrap();
    }
    let (mut before, mut seen) = (String::new(), vec![]);
    while let Some(last) = reader
        .shelf
        .jots(&before, 2, None, |_, _, _| true)
        .unwrap()
        .into_iter()
        .inspect(|f| seen.push(f.note.body.clone()))
        .last()
    {
        before = last.cursor;
    }
    assert_eq!(seen, ["4", "3", "2", "1", "0"]);
    assert!(reader.shelf.jots("nonsense", 2, None, |_, _, _| true).is_err());
}

#[test]
fn a_fact_that_isnt_a_note_is_refused() {
    let fits = |what: &str, spot, value: &str| {
        Fact { about: vec![1; 32], what: what.into(), spot, value: value.into(), at: 1 }.fits()
    };
    assert!(fits(JOT, 512, "3 256 1") && fits(JOT, 512, "") && fits(JOTTED, 256, "words"));
    for value in ["0 256 1", "3 255 1", "3 256 0", "3 256 257", "3 256", "3 256 1 1", "x"] {
        assert!(!fits(JOT, 512, value), "{value}");
    }
    assert!(!fits(JOT, 0, "3 256 1") && !fits(JOTTED, -1, "words"));
}

#[test]
fn looking_for_what_isnt_there_never_opens_every_page() {
    let [one, ..] = three();
    let reader = Reader::with(&[&one]);
    for n in 0..300 {
        reader.shelf.jot(&reader.work(&one), 1, None, Some(&n.to_string())).unwrap();
    }
    let look = || reader.shelf.jots("", 10, None, |_, _, _| false);
    let (found, [calls, ..]) = crate::shelf::db::performance::reads(look).unwrap();
    assert!(found.is_empty());
    assert!(calls <= 310, "{calls} questions for 300 notes");
}
