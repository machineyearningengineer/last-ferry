//! The same files every other program has to agree on.
use ferry_core::{
    Print, PublicKey, SecretKey,
    format::{Latest, Library, Line, Release},
    key::LOCKS,
    list,
};

#[test]
fn agrees_with_every_case() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../spec/cases.json")).unwrap();
    let by = PublicKey::read(cases["by"].as_str().unwrap()).unwrap();
    check::<Release>(&cases, by);
    check::<Latest>(&cases["lists"]["latest"], by);
    check::<Line>(&cases["lists"]["line"], by);
    check::<Library>(&cases["lists"]["library"], by);
}

fn check<L: list::List>(cases: &serde_json::Value, by: PublicKey) {
    for (kind, good) in [("accept", true), ("refuse", false)] {
        let examples = cases[kind].as_array().map(Vec::as_slice).unwrap_or_default();
        assert!(!examples.is_empty(), "missing {} {kind} cases", L::KIND);
        for case in examples {
            let (why, raw) = (&case[0], case[1].as_str().unwrap_or_default());
            assert!(!raw.is_empty(), "missing bytes for {why}");
            let got = list::open::<L>(raw.as_bytes(), by).map(|_| ());
            assert_eq!(got.is_ok(), good, "{} {why}: {got:?}", L::KIND);
        }
    }
}

/// The worked example from the standard itself, so our idea of it isn't only checked against our own.
#[test]
fn agrees_with_the_standard() {
    let example: serde_json::Value = serde_json::from_str(include_str!("rfc10073.json")).unwrap();
    let [name, secret, key, said, sig] = ["name", "secret", "key", "said", "sig"].map(|f| example[f].as_str().unwrap());
    let name = PublicKey::read(name).unwrap();
    assert_eq!(name.check(said.as_bytes(), key, sig), Ok(0));
    let half = |hex: &str| *Print::read(hex).unwrap().as_bytes();
    let (first, second) = secret.split_at(64);
    let mine = SecretKey::from_bytes([half(first), half(second)]);
    assert_eq!((mine.public(), mine.full().as_str()), (name, key), "the same secret makes the same key");
    assert_eq!(name.check(said.as_bytes(), key, &mine.sign(said.as_bytes()).unwrap()), Ok(0));
}

/// Half a signature isn't one. Each half is spoiled on its own, and then swapped for somebody else's good one.
#[test]
fn both_halves_have_to_agree() {
    let (mine, other) = (SecretKey::from_bytes([[1; 32]; 2]), SecretKey::from_bytes([[2; 32]; 2]));
    let (key, sig, theirs) = (mine.full(), mine.sign(b"hello").unwrap(), other.sign(b"hello").unwrap());
    let check = |sig: &str| mine.public().check(b"hello", &key, sig);
    assert_eq!(check(&sig), Ok(0));
    // The ML-DSA half ends exactly between two letters.
    let ((first, second), (their_first, their_second)) = (sig.split_at(3309 * 4 / 3), theirs.split_at(3309 * 4 / 3));
    for wrong in [
        format!("{their_first}{second}"),
        format!("{first}{their_second}"),
        first.into(),
        second.into(),
        format!("{sig}AAAA"),
        String::new(),
    ] {
        assert!(check(&wrong).is_err(), "{} letters", wrong.len());
    }
    assert!(mine.public().check(b"hello", &other.full(), &theirs).is_err(), "a good signature from another key");
    assert!(mine.public().check(b"hullo", &key, &sig).is_err());
}

/// All sixteen keys answer to one name, each says which it is, and none of them can pass for another.
#[test]
fn a_name_outlives_its_keys() {
    let spare = [9; 32];
    let all: Vec<SecretKey> =
        (0..LOCKS).map(|n| SecretKey::read(&SecretKey::cut(&spare, n).unwrap()).unwrap()).collect();
    let name = all[0].public();
    for (n, key) in (0..).zip(&all) {
        assert_eq!((key.public(), key.lock()), (name, n));
        assert_eq!(name.check(b"hello", &key.full(), &key.sign(b"hello").unwrap()), Ok(n));
        // Somebody with one key can't sign with it as if it were the next one.
        let next = &all[usize::from((n + 1) % LOCKS)];
        assert!(name.check(b"hello", &next.full(), &key.sign(b"hello").unwrap()).is_err());
    }
    assert_eq!(SecretKey::cut(&spare, LOCKS), None);
    // What a ferry keeps to sign with has nothing in it that another key could be made from.
    let kept = SecretKey::cut(&spare, 3).unwrap();
    assert!(!kept.windows(32).any(|some| some == spare));
    // A thief can't add a key of their own, before the real one or after it.
    let (thief, mine) = (SecretKey::from_bytes([[4; 32]; 2]), &all[0]);
    let kept = SecretKey::cut(&spare, 0).unwrap();
    for bent in [[&kept[..64], &[0; 32]].concat(), [&kept[..64], &[1; 32], &kept[64..]].concat(), kept[..95].to_vec()] {
        assert_ne!(SecretKey::read(&bent).map(|key| key.public()), Some(name), "{} bytes", bent.len());
    }
    assert!(name.check(b"hello", &thief.full(), &thief.sign(b"hello").unwrap()).is_err());
    assert!(name.check(b"hello", mine.full().split_at(40).0, &mine.sign(b"hello").unwrap()).is_err());
    let too_many = [&[1; 64][..], &[0; 32 * 16], &[0; 32]].concat();
    assert!(SecretKey::read(&too_many).is_none() && SecretKey::read(&too_many[32..]).is_some());
}
