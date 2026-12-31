//! A code somebody types, and what two devices learn from it.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::Print;
use ferry_typed::{Code, DOORS, SECRETS, Side};
use proptest::prelude::*;

fn hex<const N: usize>(text: &str) -> [u8; N] {
    let all: Vec<u8> = (0..text.len()).step_by(2).map(|n| u8::from_str_radix(&text[n..n + 2], 16).unwrap()).collect();
    let mut out = [0; N];
    out[..all.len()].copy_from_slice(&all);
    out
}
/// Appendix B.3 of draft-irtf-cfrg-cpace-14.
#[test]
fn it_is_cpace() {
    let (about, line) = (b"oc\x0bB_responder\x0bA_initiator", hex::<16>("7e4b4791d6a8ef019b936c79fb7f2c57"));
    let side = |own: &str| Side::new(b"Password", about, &line, &hex(own));
    let a = side("da3d23700a9e5699258aef94dc060dfda5ebb61f02a5ea77fad53f4ff0976d08");
    let b = side("d2316b454718c35362d83d69df6320f38578ed5984651435e2949762d900b80d");
    assert_eq!(a.says().to_string(), "d40fb265a7abeaee7939d91a585fe59f7053f982c296ec413c624c669308f87a");
    assert_eq!(b.says().to_string(), "08bcf6e9777a9c313a3db6daa510f2d398403319c2341bd506a92e672eb7e307");
    let key = hex::<64>(
        "4c5469a16b2364c4b944ebc1a79e51d1674ad47db26e8718154f59faebfaa52d8346f30aa58377117eb20d527f2cbc5c76381f7fd372e89df8239f87f2e02ed1",
    );
    let who: (&[u8], &[u8]) = (b"ADa", b"ADb");
    assert_eq!(a.hear(b.says(), true, who).unwrap().as_bytes(), &key);
    assert_eq!(b.hear(a.says(), false, who).unwrap().as_bytes(), &key);
}
/// Nothing, and what isn't a point at all. Either would let somebody know the key without the code.
#[test]
fn a_word_that_gives_the_key_away_is_refused() {
    let side = Side::new(b"12345678", b"", b"", &[7; 64]);
    for bad in [[0; 32], [255; 32], [1; 32]] {
        assert!(side.hear(Print::from_bytes(bad), true, (b"", b"")).is_none(), "{bad:?}");
    }
}
#[test]
fn only_eight_digits_are_a_code() {
    for wrong in ["", "1234567", "123456789", "1234 567x", "ferry://a", "+1234567", "１２３４５６７８", "99999999999"]
    {
        assert!(Code::read(wrong).is_none(), "{wrong}");
    }
    assert_eq!(Code::read(" 0000-1234 ").unwrap().digits(), "00001234");
    assert!(Code::new(SECRETS, 0, 1).is_none() && Code::new(0, DOORS, 1).is_none());
}
proptest! {
    #[test]
    fn a_code_leads_back_to_where_it_was_made(secret in 0..SECRETS, door in 0..DOORS, last in any::<u8>()) {
        let code = Code::new(secret, door, last).unwrap();
        let read = Code::read(&code.shown()).unwrap();
        prop_assert_eq!((read.digits(), read.door, read.last), (code.digits(), door, last));
        prop_assert_eq!(code.shown().len(), 9);
    }
    /// The same code on the same line agrees. Another code, line or name doesn't, and nobody can send a proof back.
    #[test]
    fn only_the_same_code_on_the_same_line_agrees(a in any::<[u8; 32]>(), b in any::<[u8; 32]>(), what in 0..4u8) {
        let side = |code: &[u8], line: &[u8], own: [u8; 32]| Side::new(code, b"x", line, &[own, own].concat().try_into().unwrap());
        let one = side(b"12345678", b"line", a);
        let two = side(if what == 1 { b"12345679" } else { b"12345678" }, if what == 2 { b"other" } else { b"line" }, b);
        let mine = one.hear(two.says(), true, (b"", b"key")).unwrap();
        let theirs = two.hear(one.says(), false, (b"", if what == 3 { b"yek" } else { b"key" })).unwrap();
        prop_assert_eq!(mine.proof(true) == theirs.proof(true), what == 0);
        prop_assert_eq!(mine.proof(false) == theirs.proof(false), what == 0);
        prop_assert!(mine.proof(true) != mine.proof(false));
    }
}
