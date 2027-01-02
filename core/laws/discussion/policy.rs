//! A verified decision is still subject to the rules of this group.
#![allow(clippy::unwrap_used)]
use ferry_core::{Print, PublicKey, SecretKey, list};
use ferry_discussion::{Comment, Decision, Policy, Visibility::*};

fn key(n: u8) -> PublicKey {
    SecretKey::from_bytes([[n; 32]; 2]).public()
}
fn post(by: PublicKey) -> Comment {
    Comment {
        by,
        to: key(1),
        about: Print::of(b"book"),
        number: 1,
        name: "Robin".into(),
        say: "A new story".into(),
        reply: None,
        pass: None,
        page: None,
        place: None,
    }
}
fn order(by: PublicKey, action: &str) -> Decision {
    Decision {
        by,
        to: key(1),
        action: action.into(),
        number: 1,
        previous: None,
        target: None,
        author: None,
        preset: None,
        blocked: None,
        pause: None,
        off: None,
        slow: None,
        why: None,
    }
}
fn undo(by: PublicKey, of: &Decision) -> Decision {
    Decision { target: Some(of.id().unwrap().to_string()), ..order(by, "undo") }
}
fn person(by: PublicKey, action: &str, who: PublicKey) -> Decision {
    Decision { target: Some(who.to_string()), ..order(by, action) }
}
fn review(by: PublicKey, action: &str, post: &Comment) -> Decision {
    Decision { author: Some(post.by), target: Some(post.id().unwrap().to_string()), ..order(by, action) }
}
fn rules(preset: &str) -> Decision {
    Decision { preset: Some(preset.into()), ..order(key(1), "rules") }
}

#[test]
fn a_delegate_cannot_change_rules_manage_roles_or_moderate_a_peer() {
    let (owner, a, b, reader) = (key(1), key(2), key(3), key(4));
    let mut p = Policy::new(owner);
    assert!(p.can_review(owner));
    assert!(p.apply(&person(a, "grant", a)).is_err());
    for who in [a, b] {
        p.apply(&person(owner, "grant", who)).unwrap();
        assert!(p.can_review(who));
    }
    assert!(p.apply(&Decision { by: a, ..rules("quiet") }).is_err());
    assert!(p.settings().is_none());
    for action in ["grant", "revoke"] {
        assert!(p.apply(&person(a, action, reader)).is_err());
    }
    for who in [owner, a, b] {
        for action in ["ban", "unban"] {
            assert!(p.apply(&person(a, action, who)).is_err());
        }
        for action in ["approve", "hide"] {
            assert!(p.apply(&review(a, action, &post(who))).is_err());
        }
    }
    assert!(p.apply(&person(owner, "ban", owner)).is_err());
    p.apply(&person(owner, "revoke", b)).unwrap();
    assert!(!p.can_review(b));
    assert!(p.apply(&review(b, "hide", &post(reader))).is_err());
    assert!(p.apply(&Decision { to: b, ..person(owner, "grant", reader) }).is_err());
    assert!(!p.can_review(reader));
}

#[test]
fn a_ban_hides_even_approved_words_and_a_reviewer_loses_power_when_banned() {
    let (owner, helper, reader) = (key(1), key(2), key(3));
    let mut p = Policy::new(owner);
    let text = post(reader);
    let id = text.id().unwrap();
    p.apply(&person(owner, "grant", helper)).unwrap();
    p.apply(&review(helper, "approve", &text)).unwrap();
    p.apply(&person(helper, "ban", reader)).unwrap();
    assert!(p.banned(reader) && p.check_post(reader).is_err());
    assert_eq!(p.visibility(id, &text), Hidden);
    p.apply(&person(helper, "unban", reader)).unwrap();
    assert_eq!(p.visibility(id, &text), Shown);
    p.apply(&person(owner, "ban", helper)).unwrap();
    assert!(!p.can_review(helper));
    assert!(p.apply(&review(helper, "hide", &text)).is_err());
}

#[test]
fn approval_trusts_the_writer_but_does_not_override_a_blocked_phrase_or_another_posts_review() {
    let (owner, writer) = (key(1), key(2));
    let mut p = Policy::new(owner);
    let first = post(writer);
    let id = first.id().unwrap();
    let later = Comment { number: 2, ..first.clone() };
    let later_id = later.id().unwrap();
    assert_eq!(p.visibility(id, &first), Shown);
    let normal = Decision { blocked: Some("Free   gifts\n猫".into()), ..rules("normal") };
    p.apply(&normal).unwrap();
    assert_eq!(p.settings(), Some(&normal));
    assert_eq!(p.visibility(id, &first), Waiting);
    p.apply(&review(owner, "approve", &first)).unwrap();
    assert_eq!(p.visibility(later_id, &later), Shown);
    for held in
        [Comment { name: "猫".into(), ..first.clone() }, Comment { say: "Get FREE gifts".into(), ..first.clone() }]
    {
        assert_eq!(p.visibility(held.id().unwrap(), &held), Waiting);
    }
    p.apply(&review(owner, "hide", &first)).unwrap();
    assert_eq!(p.visibility(id, &first), Hidden);
    assert_eq!(p.visibility(later_id, &later), Shown);
    p.apply(&rules("quiet")).unwrap();
    assert_eq!(p.visibility(later_id, &later), Waiting);
    p.apply(&review(owner, "approve", &first)).unwrap();
    assert_eq!(p.visibility(id, &first), Shown);
    assert_eq!(p.visibility(id, &post(key(3))), Waiting);
    assert_eq!(p.visibility(id, &Comment { to: key(3), ..first }), Hidden);
}

#[test]
fn posting_switches_do_not_erase_or_hide_old_words() {
    let (owner, writer) = (key(1), key(2));
    let mut p = Policy::new(owner);
    let text = post(writer);
    let id = text.id().unwrap();
    p.apply(&Decision { pause: Some(1), ..rules("lively") }).unwrap();
    assert!(p.check_post(writer).is_err() && p.check_post(owner).is_ok());
    p.apply(&review(owner, "approve", &text)).unwrap();
    assert!(p.check_post(writer).is_ok());
    p.apply(&Decision { off: Some(1), ..rules("lively") }).unwrap();
    assert!(p.check_post(owner).is_err() && p.check_post(writer).is_err());
    assert_eq!(p.visibility(id, &text), Shown);
    p.apply(&Decision { off: Some(0), pause: Some(0), ..rules("normal") }).unwrap();
    assert!(p.check_post(key(3)).is_ok());
}

#[test]
fn only_one_action_per_signed_decision() {
    let signer = SecretKey::from_bytes([[1; 32]; 2]);
    let owner = signer.public();
    let grant = person(owner, "grant", key(2));
    let hide = review(owner, "hide", &post(key(2)));
    let settings = rules("quiet");
    for good in [&grant, &hide, &settings] {
        assert!(list::seal(good, &signer).is_ok());
    }
    for bad in [
        order(owner, "anything"),
        order(owner, "rules"),
        rules("other"),
        Decision { number: 0, ..grant.clone() },
        Decision { off: Some(0), ..grant.clone() },
        Decision { target: hide.target.clone(), ..grant.clone() },
        Decision { author: Some(owner), ..grant.clone() },
        Decision { slow: Some(2), ..settings.clone() },
        Decision { slow: Some(1), ..grant.clone() },
        Decision { why: Some(" ".into()), ..grant.clone() },
        Decision { why: Some("two\nlines".into()), ..hide.clone() },
        Decision { why: Some("x".repeat(201)), ..hide.clone() },
        Decision { action: "undo".into(), ..grant.clone() },
        Decision { action: "undo".into(), ..hide.clone() },
        Decision { action: "trust".into(), ..hide.clone() },
        Decision { author: None, ..hide.clone() },
        Decision { target: grant.target, ..hide.clone() },
        Decision { preset: Some("quiet".into()), ..hide.clone() },
        Decision { target: hide.target, ..settings.clone() },
        Decision { pause: Some(2), ..settings.clone() },
        Decision { off: Some(3), ..settings.clone() },
        Decision { blocked: Some("line\n  ".into()), ..settings.clone() },
        Decision { blocked: Some("a\x1bb".into()), ..settings.clone() },
        Decision { blocked: Some("猫".repeat(81)), ..settings.clone() },
        Decision { blocked: Some(vec!["x"; 101].join("\n")), ..settings.clone() },
    ] {
        assert!(list::seal(&bad, &signer).is_err());
        assert!(Policy::new(owner).apply(&bad).is_err());
    }
}

#[test]
fn undoing_puts_back_what_was_there_before_and_nothing_else() {
    let (owner, writer) = (key(1), key(2));
    let mut p = Policy::new(owner);
    let text = post(writer);
    let id = text.id().unwrap();
    let quiet = rules("quiet");
    p.apply(&quiet).unwrap();
    // A hidden comment that was waiting for review waits again. Undoing never approves.
    let hide = review(owner, "hide", &text);
    p.apply(&hide).unwrap();
    p.apply(&undo(owner, &hide)).unwrap();
    assert_eq!(p.visibility(id, &text), Waiting);
    assert!(!p.trusts(writer));
    let approve = Decision { number: 2, ..review(owner, "approve", &text) };
    p.apply(&approve).unwrap();
    let again = Decision { number: 3, ..review(owner, "hide", &text) };
    p.apply(&again).unwrap();
    p.apply(&undo(owner, &again)).unwrap();
    assert_eq!(p.visibility(id, &text), Shown);
    p.apply(&undo(owner, &approve)).unwrap();
    assert_eq!(p.visibility(id, &text), Waiting);
    assert!(!p.trusts(writer));
    // Rules go back to the ones before.
    let off = Decision { number: 4, off: Some(1), blocked: Some("gifts".into()), ..rules("lively") };
    p.apply(&off).unwrap();
    assert!(p.check_post(writer).is_err());
    p.apply(&undo(owner, &off)).unwrap();
    assert_eq!(p.settings(), Some(&quiet));
    assert!(p.check_post(writer).is_ok());
}

#[test]
fn undoing_an_older_decision_leaves_a_newer_one_standing() {
    let (owner, writer) = (key(1), key(2));
    let mut p = Policy::new(owner);
    let all: Vec<_> = [(1, "ban"), (2, "unban"), (3, "ban")]
        .map(|(number, action)| Decision { number, ..person(owner, action, writer) })
        .into();
    for d in &all {
        p.apply(d).unwrap();
    }
    p.apply(&undo(owner, &all[0])).unwrap();
    assert!(p.banned(writer));
    p.apply(&undo(owner, &all[2])).unwrap();
    assert!(!p.banned(writer));
}

#[test]
fn only_the_owner_undoes_and_a_moderator_gets_their_place_back() {
    let (owner, a, b, reader) = (key(1), key(2), key(3), key(4));
    let mut p = Policy::new(owner);
    let grants = [a, b].map(|who| person(owner, "grant", who));
    for grant in &grants {
        p.apply(grant).unwrap();
    }
    let text = post(reader);
    let wrong = [person(a, "ban", reader), review(a, "hide", &text)];
    for d in &wrong {
        p.apply(d).unwrap();
    }
    for who in [a, b, reader] {
        assert!(p.apply(&undo(who, &wrong[0])).is_err());
    }
    for d in &wrong {
        p.apply(&undo(owner, d)).unwrap();
        assert!(p.apply(&undo(owner, d)).is_err(), "once is enough");
        assert!(p.apply(&undo(owner, &undo(owner, d))).is_err(), "an undo is final");
    }
    assert_eq!(p.visibility(text.id().unwrap(), &text), Shown);
    let ban = person(owner, "ban", a);
    p.apply(&ban).unwrap();
    assert!(!p.can_review(a));
    p.apply(&undo(owner, &ban)).unwrap();
    assert!(p.can_review(a));
    // What they decided while they were a moderator still stands once they aren't one.
    let fair = Decision { number: 9, ..person(a, "ban", reader) };
    p.apply(&fair).unwrap();
    p.apply(&undo(owner, &grants[0])).unwrap();
    assert!(!p.can_review(a) && p.banned(reader));
    assert!(p.apply(&undo(owner, &person(owner, "ban", b))).is_err(), "that was never decided");
}

#[test]
fn somebody_can_be_let_speak_while_newcomers_wait() {
    let (owner, helper, writer) = (key(1), key(2), key(3));
    let mut p = Policy::new(owner);
    p.apply(&person(owner, "grant", helper)).unwrap();
    p.apply(&Decision { pause: Some(1), slow: Some(1), ..rules("normal") }).unwrap();
    assert!(p.slow() && p.check_post(writer).is_err());
    let trust = person(helper, "trust", writer);
    p.apply(&trust).unwrap();
    assert!(p.trusts(writer) && p.check_post(writer).is_ok() && p.check_post(key(4)).is_err());
    assert_eq!(p.visibility(post(writer).id().unwrap(), &post(writer)), Shown);
    p.apply(&undo(owner, &trust)).unwrap();
    assert!(p.check_post(writer).is_err());
    p.apply(&rules("lively")).unwrap();
    assert!(!p.slow() && p.check_post(writer).is_ok());
}

#[test]
fn a_ban_or_a_hidden_comment_stands_until_somebody_changes_it() {
    let (owner, writer) = (key(1), key(2));
    let mut p = Policy::new(owner);
    let all: Vec<_> = [(1, "ban"), (2, "unban"), (3, "ban"), (4, "ban")]
        .map(|(number, action)| Decision { number, ..person(owner, action, writer) })
        .into();
    let ids: Vec<_> = all.iter().map(|d| d.id().unwrap()).collect();
    let stand = |p: &Policy| ids.iter().map(|id| p.stands(*id)).collect::<Vec<_>>();
    assert_eq!(stand(&p), [false; 4], "nothing was decided yet");
    p.apply(&all[0]).unwrap();
    assert_eq!(stand(&p), [true, false, false, false]);
    p.apply(&all[1]).unwrap();
    assert_eq!(stand(&p), [false; 4], "they were let back in, and that isn't a ban");
    p.apply(&all[2]).unwrap();
    p.apply(&all[3]).unwrap();
    assert_eq!(stand(&p), [false, false, true, true], "the first one was over before these");
    p.apply(&undo(owner, &all[2])).unwrap();
    assert_eq!(stand(&p), [false, false, false, true]);
    // Without the unban, the first one was never over.
    p.apply(&undo(owner, &all[1])).unwrap();
    assert_eq!(stand(&p), [true, false, false, true]);

    let text = post(writer);
    let hide = review(owner, "hide", &text);
    p.apply(&hide).unwrap();
    assert!(p.stands(hide.id().unwrap()));
    let approve = Decision { number: 9, ..review(owner, "approve", &text) };
    p.apply(&approve).unwrap();
    assert!(!p.stands(hide.id().unwrap()) && !p.stands(approve.id().unwrap()));
    let quiet = rules("quiet");
    p.apply(&quiet).unwrap();
    assert!(!p.stands(quiet.id().unwrap()), "rules are about nobody");
}
