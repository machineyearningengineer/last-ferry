//! The same files every other program has to agree on.
use ferry_core::{PublicKey, format::Release, list};

#[test]
fn agrees_with_every_case() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../spec/cases.json")).unwrap();
    let by = PublicKey::read(cases["by"].as_str().unwrap()).unwrap();
    for (kind, good) in [("accept", true), ("refuse", false)] {
        for case in cases[kind].as_array().unwrap() {
            let (why, raw) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
            let got = list::open::<Release>(raw.as_bytes(), by);
            assert_eq!(got.is_ok(), good, "{why}: {got:?}");
        }
    }
}
