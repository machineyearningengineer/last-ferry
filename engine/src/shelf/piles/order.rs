//! Where a comic goes in a pile. Each has a place of its own, written so there's always room for another between two of
//! them. Moving one changes nothing about the rest, so two devices can both move things and still agree.
use std::cmp::Ordering;

const DIGITS: &[u8; 32] = b"0123456789abcdefghijklmnopqrstuv";
/// How many digits count the comics. What's after them only divides the gaps.
const HEAD: usize = 8;
const MIDDLE: u64 = 1 << 39;
/// Longer than this and the whole pile is spaced out again.
pub(super) const LONG: usize = 300;

fn digit(b: u8) -> Option<usize> {
    DIGITS.iter().position(|d| *d == b)
}
fn write(n: u64, long: usize) -> String {
    (0..long).rev().map(|at| char::from(DIGITS[(n >> (5 * at)) as usize % DIGITS.len()])).collect()
}
fn head(place: &str) -> Option<u64> {
    u64::from_str_radix(place.get(..HEAD)?, 32).ok()
}
/// Whether this is a place that something can go before and after.
pub(crate) fn sound(place: &str) -> bool {
    place.len() > HEAD && place.bytes().all(|b| digit(b).is_some()) && !place.ends_with('0')
}
/// Two that go in the same gap at once still need different places, so each ends with its own number. It never ends in a
/// nothing, because there'd be no room before that.
fn own(place: String, number: i64) -> String {
    place + &write(number.unsigned_abs(), 10) + "1"
}
/// The place of the one that's this far down, in a pile where nothing has moved.
pub(super) fn nth(n: usize, number: i64) -> String {
    own(write(MIDDLE + n as u64, HEAD), number)
}
/// A place after `low` and before `high`, for the comic with this number.
pub(super) fn between(low: Option<&str>, high: Option<&str>, number: i64) -> String {
    let low = low.filter(|place| sound(place));
    let high = high.filter(|place| sound(place) && low.is_none_or(|low| low.cmp(place) == Ordering::Less));
    let near = match (low.and_then(head), high.and_then(head)) {
        (None, None) => Some(MIDDLE),
        (Some(low), None) => Some(low + 1).filter(|n| *n < MIDDLE * 2),
        (None, Some(high)) => high.checked_sub(1),
        (Some(low), Some(high)) => Some(low.midpoint(high)).filter(|n| *n > low),
    };
    own(near.map_or_else(|| halfway(low.unwrap_or(""), high), |n| write(n, HEAD)), number)
}
/// The shortest text after `low` and before `high`, whatever is written after it.
fn halfway(low: &str, high: Option<&str>) -> String {
    let (mut out, mut high) = (String::new(), high);
    for at in 0.. {
        let from = low.as_bytes().get(at).and_then(|b| digit(*b)).unwrap_or(0);
        let to = high.map_or(DIGITS.len(), |high| high.as_bytes().get(at).and_then(|b| digit(*b)).unwrap_or(0));
        if to > from + 1 {
            out.push(char::from(DIGITS[from.midpoint(to)]));
            break;
        }
        out.push(char::from(DIGITS[from]));
        high = high.filter(|_| to == from);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn number() -> impl Strategy<Value = i64> {
        1_i64 << 48..1 << 49
    }
    proptest! {
        #[test]
        fn there_is_always_room(moves in prop::collection::vec((0_usize..100, number()), 1..200)) {
            let mut all: Vec<String> = vec![];
            for (at, number) in moves {
                let at = at % (all.len() + 1);
                let low = at.checked_sub(1).map(|n| all[n].clone());
                let high = all.get(at).cloned();
                let new = between(low.as_deref(), high.as_deref(), number);
                prop_assert!(sound(&new), "{}", new);
                prop_assert!(low.is_none_or(|low| low < new), "{:?} {}", at, new);
                prop_assert!(high.is_none_or(|high| new < high), "{:?} {}", at, new);
                all.insert(at, new);
            }
        }
        #[test]
        fn the_same_gap_makes_two_places(a in number(), b in number(), c in number(), d in number(), e in number()) {
            prop_assume!(c != d);
            let low = between(None, None, a);
            let high = between(Some(&low), None, b);
            let [one, two] = [c, d].map(|n| between(Some(&low), Some(&high), n));
            prop_assert_ne!(&one, &two);
            let (first, second) = if one < two { (one, two) } else { (two, one) };
            let mid = between(Some(&first), Some(&second), e);
            prop_assert!(first < mid && mid < second);
        }
    }
    #[test]
    fn a_long_pile_has_short_places() {
        let mut last = between(None, None, 1 << 48);
        for _ in 0..10_000 {
            last = between(Some(&last), None, 1 << 48);
        }
        assert_eq!(last.len(), HEAD + 11);
        // Always just before the last one that moved is the hardest there is.
        let (low, mut high) = (nth(0, 1 << 48), nth(1, 1 << 48));
        let mut moved = 0;
        while high.len() < LONG {
            high = between(Some(&low), Some(&high), 1 << 48);
            moved += 1;
        }
        assert!(moved > 1000, "{moved}");
    }
    #[test]
    fn what_makes_no_sense_is_never_in_the_way() {
        for (low, high) in [("", ""), ("0", "0"), ("zz", "~"), ("vvvvvvvvv", "vvvvvvvvv"), ("vvvvvvvv1", "000000001")] {
            assert!(sound(&between(Some(low), Some(high), 1 << 48)), "{low} {high}");
        }
    }
}
