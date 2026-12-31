//! What has to be true of reading order.
use super::key;
use proptest::prelude::*;

/// The order people expect, written the slow and obvious way.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Run {
    Number(usize, String),
    Words(String),
}
fn runs(name: &str) -> Vec<Run> {
    let letters: Vec<char> = name.chars().collect();
    let same = |a: &char, b: &char| a.is_ascii_digit() == b.is_ascii_digit();
    let one = |run: &[char]| match run[0].is_ascii_digit() {
        true => {
            let digits = run.iter().collect::<String>().trim_start_matches('0').to_string();
            Run::Number(digits.len(), digits)
        }
        false => Run::Words(run.iter().flat_map(|c| c.to_lowercase()).collect()),
    };
    letters.chunk_by(same).map(one).collect()
}

proptest! {
    #[test]
    fn names_sort_like_the_slow_way(a in "[ab\\x00\\x01A0129 é]{0,8}", b in "[ab\\x00\\x01A0129 é]{0,8}") {
        prop_assert_eq!(key(&a).cmp(&key(&b)), (runs(&a), &a).cmp(&(runs(&b), &b)));
    }
}

#[test]
fn pages_sort_the_way_people_count() {
    let mut names = ["page 10", "page 2", "Page 1", "page 002b", "cover", "page 1000", "9", "10"];
    names.sort_by_key(|n| key(n));
    assert_eq!(names, ["9", "10", "cover", "Page 1", "page 2", "page 002b", "page 10", "page 1000"]);
    // One picture that's two pages, and one that was put in later.
    let mut names = ["10", "012-013", "011", "014", "003a", "2", "004", "003"];
    names.sort_by_key(|n| key(n));
    assert_eq!(names, ["2", "003", "003a", "004", "10", "011", "012-013", "014"]);
    assert!(key("a\0b") != key("a") && key("Ab") != key("ab"));
    assert!(key("a1") < key("a\0\0"), "a zero inside a name was taken for its end");
}
