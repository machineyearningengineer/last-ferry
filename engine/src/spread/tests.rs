//! What has to be true of pages side by side.
use super::{Shift, around, covered, online, upright};
use crate::shelf::Found;
use ferry_core::{Picture, Print, picture::Size};
use proptest::{collection::vec, prelude::*};

const PAGE: Size = Size { wide: 1000, tall: 1467 };
const ACROSS: Size = Size { wide: 2000, tall: 1467 };
const STRIP: Size = Size { wide: 800, tall: 9000 };

/// With nothing known but the shapes, and nothing chosen.
fn rows(pages: &[Size]) -> Vec<usize> {
    super::rows(pages, false, Shift::default())
}
fn shapes(kinds: &[usize]) -> Vec<Size> {
    kinds.iter().map(|k| [PAGE, ACROSS, STRIP][*k]).collect()
}
/// Where each pair starts.
fn pairs(rows: &[usize]) -> Vec<usize> {
    let starts = rows.iter().scan(0, |at, n| Some(std::mem::replace(at, *at + n)));
    starts.zip(rows).filter(|(_, n)| **n == 2).map(|(at, _)| at).collect()
}

proptest! {
    #[test]
    fn every_page_is_shown_once_and_only_pages_share(kinds in vec(0..3usize, 0..60)) {
        let pages: Vec<Size> = kinds.iter().map(|k| [PAGE, ACROSS, STRIP][*k]).collect();
        let mut at = 0;
        for n in rows(&pages) {
            prop_assert!(n == 1 || (n == 2 && pages[at..at + 2] == [PAGE, PAGE]), "a row of {n} at page {at}");
            at += n;
        }
        prop_assert_eq!(at, pages.len());
    }
    #[test]
    fn a_drawing_across_two_pages_never_leaves_an_odd_page_before_it(before in 0..40usize, after in 0..40usize) {
        let pages = [vec![PAGE; before], vec![ACROSS], vec![PAGE; after]].concat();
        let odd = |n: usize| n % 2;
        let first = [vec![1; odd(before)], vec![2; before / 2], vec![1], vec![2; after / 2], vec![1; odd(after)]];
        prop_assert_eq!(rows(&pages), first.concat());
    }
    #[test]
    fn a_shift_moves_every_pair_and_shifting_back_undoes_it(kinds in vec(0..3usize, 0..60), cover: bool) {
        let pages = shapes(&kinds);
        let on = Shift::default().set(&pages, true);
        prop_assert!(on.moves(&pages) && on.set(&pages, false) == Shift::default() && Shift::read(on.name()) == on);
        let (was, now) = (super::rows(&pages, cover, Shift::default()), super::rows(&pages, cover, on));
        prop_assert_eq!(now.iter().sum::<usize>(), pages.len());
        prop_assert!(pairs(&was).iter().all(|at| !pairs(&now).contains(at)), "{was:?} {now:?}");
        for at in pairs(&now) {
            prop_assert!(pages[at..at + 2] == [PAGE, PAGE] && (at > 0 || !cover));
        }
    }
    #[test]
    fn a_shift_for_chapters_that_say_nothing_leaves_the_rest_alone(before in 0..20usize, after in 0..20usize) {
        let (plain, drawn) = (vec![PAGE; before], [vec![PAGE; before], vec![ACROSS], vec![PAGE; after]].concat());
        let on = Shift::default().set(&plain, true);
        prop_assert_eq!(super::rows(&drawn, false, on), rows(&drawn));
    }
    #[test]
    fn what_was_on_the_screen_never_moves(
        kinds in vec(0..3usize, 1..60), known in 0..60usize, seen in vec(any::<bool>(), 60), cover: bool, shift: bool,
    ) {
        // At first every page is taken for an ordinary one. Then the real shapes arrive, in any order.
        let (real, guess) = (shapes(&kinds), vec![PAGE; kinds.len()]);
        let known = known.min(real.len());
        let some = [&real[..known], &guess[known..]].concat();
        let shift = Shift { plain: shift, drawn: shift };
        let before = super::rows(&some, cover, shift);
        let mut at = 0;
        let mut kept = vec![];
        for (n, seen) in before.iter().zip(seen) {
            if seen {
                kept.push((at, *n));
            }
            at += n;
        }
        let after = around(&real, &kept, cover, shift);
        prop_assert_eq!(after.iter().sum::<usize>(), real.len());
        let whole = |from: usize, n: usize| {
            let starts: Vec<usize> = after.iter().scan(0, |at, n| Some(std::mem::replace(at, *at + n))).collect();
            starts.iter().zip(&after).any(|(at, count)| *at == from && *count == n)
        };
        for (from, n) in kept {
            if n == 1 || real[from..from + 2].iter().all(upright) {
                prop_assert!(whole(from, n), "{before:?} became {after:?}, which moved {from}");
            } else {
                prop_assert!(whole(from, 1), "{before:?} became {after:?}, which moved {from}");
            }
        }
        for at in pairs(&after) {
            prop_assert!(real[at..at + 2].iter().all(upright));
        }
    }
    #[test]
    fn any_size_at_all_is_fine(sizes in vec((any::<u32>(), any::<u32>()), 0..30)) {
        let pages: Vec<Size> = sizes.iter().map(|&(wide, tall)| Size { wide, tall }).collect();
        prop_assert_eq!(rows(&pages).iter().sum::<usize>(), pages.len());
    }
}

#[test]
fn only_page_shapes_pair_up() {
    let two = |wide, tall| rows(&[Size { wide, tall }; 2]);
    assert_eq!(two(100, 101), [2]);
    assert_eq!(two(100, 199), [2]);
    assert_eq!(two(100, 100), [1, 1]);
    assert_eq!(two(100, 200), [1, 1]);
    // A square is a drawing on its own too, so the page before it is a cover.
    assert_eq!(rows(&[PAGE, PAGE, PAGE, Size { wide: 9, tall: 9 }]), [1, 2, 1]);
    // A strip isn't a drawing across two pages, so it says nothing about covers.
    assert_eq!(rows(&[PAGE, PAGE, PAGE, STRIP]), [2, 1, 1]);
}

#[test]
fn a_first_page_called_a_cover_stands_alone() {
    let rows = |pages: &[Size]| super::rows(pages, true, Shift::default());
    assert_eq!(rows(&[PAGE; 6]), [1, 2, 2, 1]);
    // The drawing still ends in a pair on each side, so the page after the cover is alone too.
    assert_eq!(rows(&[PAGE, PAGE, PAGE, PAGE, ACROSS, PAGE, PAGE]), [1, 1, 2, 1, 2]);
    assert_eq!(rows(&[PAGE, PAGE, PAGE, ACROSS]), [1, 2, 1]);
    assert_eq!(rows(&[ACROSS, PAGE, PAGE]), [1, 2]);
    let named = |name: &str| {
        let (print, kind) = (Print::of(b""), Picture::Png.into());
        covered(&[Found { name: name.into(), print, kind, size: PAGE, bytes: 1, start: 0, packed: 1, squeezed: false }])
    };
    assert!(named("Cover.jpg") && named("ch 1/000 cover.png") && named("x_cover_01.webp"));
    assert!(!named("001.png") && !named("discovery.png") && !named("cover/001.png") && !named(""));
}

#[test]
fn pages_that_arrive_online_pair_up_around_what_you_saw() {
    let ask = |told: &str| online(told).unwrap();
    let page = "[2,3]";
    let of = |pages: &[&str], rest: &str| ask(&format!("{{\"pages\":[{}]{rest}}}", pages.join(",")));
    // You're on 1 and 2 when 4 turns out to be a drawing. Then 3 is alone, and 5 and 6 are a pair.
    let drawn = [page, page, page, "[3,2]", page, page, page];
    assert_eq!(of(&drawn, "")["rows"], serde_json::json!([1, 2, 1, 2, 1]));
    assert_eq!(of(&drawn, ",\"kept\":[[0,2]]")["rows"], serde_json::json!([2, 1, 1, 2, 1]));
    // Coming back from page 5, the pages before it still meet it.
    assert_eq!(of(&[page; 7], ",\"kept\":[[4,2]]")["rows"], serde_json::json!([2, 2, 2, 1]));
    assert_eq!(of(&drawn, ",\"kept\":[[5,2]]")["rows"], serde_json::json!([1, 2, 1, 1, 2]));
    // Shifting is about chapters like this one.
    let on = of(&[page; 5], ",\"flip\":[1,2]");
    assert_eq!(on, serde_json::json!({ "rows": [1, 2, 2], "shift": "plain", "shifted": true }));
    let both = of(&drawn, ",\"shift\":\"plain\",\"flip\":[1,1]");
    assert_eq!((&both["shift"], &both["shifted"]), (&"drawn".into(), &true.into()));
    // You still see 1 and 2 together, from before 4 came. Pairing them another way is what 4 says already.
    let late = of(&drawn, ",\"flip\":[1,2]");
    assert_eq!(late, serde_json::json!({ "rows": [1, 2, 1, 2, 1], "shift": "plain", "shifted": false }));
    // So the next chapter starts out right, before its drawing comes.
    assert_eq!(of(&[page; 7], ",\"shift\":\"plain\"")["rows"], serde_json::json!([1, 2, 2, 2]));
    assert!(online("{}").is_err());
}
