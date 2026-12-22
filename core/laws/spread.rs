//! What has to be true of pages side by side.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing, clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::{picture::Size, spread::rows};
use proptest::{collection::vec, prelude::*};

const PAGE: Size = Size { wide: 1000, tall: 1467 };
const ACROSS: Size = Size { wide: 2000, tall: 1467 };
const STRIP: Size = Size { wide: 800, tall: 9000 };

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
