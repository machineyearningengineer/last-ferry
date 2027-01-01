//! Rules for a discussion on one chapter.
#![allow(clippy::unwrap_used)]
use ferry_core::{Print, SecretKey, list};
use ferry_discussion::{Comment, Decision, Response};

#[test]
fn signed_discussion_cases() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../spec/cases.json")).unwrap();
    let by = ferry_core::PublicKey::read(cases["by"].as_str().unwrap()).unwrap();
    check::<Comment>(&cases, by);
    check::<Decision>(&cases, by);
    check::<Response>(&cases, by);
}

fn check<L: list::List>(cases: &serde_json::Value, by: ferry_core::PublicKey) {
    for (result, good) in [("accept", true), ("refuse", false)] {
        for case in cases["lists"][L::KIND][result].as_array().unwrap() {
            let raw = case[1].as_str().unwrap().as_bytes();
            let got = list::open::<L>(raw, by).map(|_| ());
            assert_eq!(got.is_ok(), good, "{} {}: {got:?}", L::KIND, case[0]);
            if let Some(id) = case[2].as_str() {
                let (got, list) = ferry_discussion::open::<L>(raw).unwrap();
                assert_eq!(got.to_string(), id, "{} {}", L::KIND, case[0]);
                // Folders from before this rule used what the reader could parse. Nothing in them may change its ID.
                let parsed = Print::of(&serde_json::to_vec(&list).unwrap());
                assert_eq!(got == parsed, !raw.windows(6).any(|w| w == b"stormy"), "{} {}", L::KIND, case[0]);
            }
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
    let (id, _) = ferry_discussion::open::<Comment>(&list::seal(&post, &alice).unwrap()).unwrap();
    let mut action =
        Response { by: bob.public(), to: post.to, about: post.about, number: 2, comment: id, action: "retract".into() };
    assert!(!action.applies(id, &post));
    action.by = alice.public();
    assert!(action.applies(id, &post));
    action.to = alice.public();
    assert!(!action.applies(id, &post));
    for bad in [" ".into(), "x".repeat(2001), "a\x1bb".into()] {
        post.say = bad;
        assert!(list::seal(&post, &alice).is_err());
    }
    post.say = "猫".repeat(2000);
    assert!(list::seal(&post, &alice).is_ok());
    post.page = Some(0);
    assert!(list::seal(&post, &alice).is_err());
}
