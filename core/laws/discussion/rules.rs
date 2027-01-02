//! Rules for a discussion on one chapter.
#![allow(clippy::unwrap_used)]
use ferry_core::{Print, SecretKey, list};
use ferry_discussion::{Comment, Decision, Note, Response};

#[test]
fn signed_discussion_cases() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../spec/cases.json")).unwrap();
    let by = ferry_core::PublicKey::read(cases["by"].as_str().unwrap()).unwrap();
    check::<Comment>(&cases, by);
    check::<Decision>(&cases, by);
    check::<Response>(&cases, by);
    check::<Note>(&cases, by);
}

fn check<L: list::List>(cases: &serde_json::Value, by: ferry_core::PublicKey) {
    for (result, good) in [("accept", true), ("refuse", false)] {
        for case in cases["lists"][L::KIND][result].as_array().unwrap() {
            let raw = case[1].as_str().unwrap().as_bytes();
            let got = list::open::<L>(raw, by).map(|_| ());
            assert_eq!(got.is_ok(), good, "{} {}: {got:?}", L::KIND, case[0]);
        }
    }
}

#[test]
fn only_the_writer_can_take_words_back_in_the_right_group() {
    let alice = SecretKey::from_bytes([[1; 32]; 2]);
    let bob = SecretKey::from_bytes([[2; 32]; 2]);
    let mut post = Comment {
        by: alice.public(),
        to: bob.public(),
        about: Print::of(b"chapter"),
        number: 1,
        page: Some(4),
        say: "Hello".into(),
        reply: None,
        name: "A".into(),
        pass: None,
        place: None,
    };
    let id = post.id().unwrap();
    let mut action =
        Response { by: bob.public(), to: post.to, about: post.about, number: 2, comment: id, action: "retract".into() };
    assert!(!action.applies(&post));
    action.by = alice.public();
    assert!(action.applies(&post));
    action.to = alice.public();
    assert!(!action.applies(&post));
    for bad in [" ".into(), "x".repeat(2001), "a\x1bb".into()] {
        post.say = bad;
        assert!(list::seal(&post, &alice).is_err());
    }
    post.say = "猫".repeat(2000);
    assert!(list::seal(&post, &alice).is_ok());
    post.page = Some(0);
    assert!(list::seal(&post, &alice).is_err());
}

#[test]
fn a_note_is_short_plain_and_asks_for_one_thing() {
    let signer = SecretKey::from_bytes([[1; 32]; 2]);
    let note = |action: &str, say: String| Note {
        by: signer.public(),
        to: signer.public(),
        number: 1,
        action: action.into(),
        of: Print::of(b"comment"),
        say,
    };
    for (action, most) in [("report", 200), ("appeal", 500)] {
        assert!(list::seal(&note(action, "猫".repeat(most)), &signer).is_ok());
        for bad in [String::new(), " ".into(), "a\x1bb".into(), "two\nlines".into(), "x".repeat(most + 1)] {
            assert!(list::seal(&note(action, bad), &signer).is_err());
        }
    }
    assert!(list::seal(&note("vote", "Hi".into()), &signer).is_err());
    assert!(list::seal(&Note { number: 0, ..note("report", "Hi".into()) }, &signer).is_err());
}
