//! Finding a page’s panels, and which to read first.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)] // a crash in a test is a failed test
mod ink;
mod marks;
mod pages;
use ferry_panels::{Found, Panel, find, in_order};
use marks::Marks;
use pages::{Kind, Page, draw};

fn look(page: &Page) -> Found {
    find(&page.gray, page.wide, page.tall, page.right_to_left)
}
/// Pages nothing was tuned on.
fn marks(kind: Kind) -> Marks {
    let mut marks = Marks::default();
    for seed in 1_000..1_020 {
        let page = draw(kind, seed);
        let (w, h) = (page.wide as f32, page.tall as f32);
        let share = |b: &[f32; 4]| Panel { left: b[0] / w, top: b[1] / h, right: b[2] / w, bottom: b[3] / h };
        marks.add(look(&page).sure(), &page.truth.iter().map(share).collect::<Vec<_>>());
    }
    marks
}

#[test]
fn plain_pages_are_found_whole_and_in_order() {
    for kind in [Kind::Grid, Kind::Stack, Kind::Dark, Kind::Dirty, Kind::Four, Kind::Pinwheel, Kind::Spread] {
        let m = marks(kind);
        assert!(m.exact * 100 >= m.pages * 95 && m.in_order == m.ordered, "{kind:?}: {m:?}");
    }
}
/// Gaps that lean, art that runs off the page, and bubbles over a gap. What it can’t do, it has to know it can’t.
#[test]
fn harder_pages_are_mostly_found_and_seldom_wrong() {
    for (kind, exact, wrong) in
        [(Kind::Bleed, 60, 15), (Kind::Crossed, 65, 25), (Kind::Leaning, 75, 10), (Kind::Strip, 75, 20)]
    {
        let m = marks(kind);
        assert!(m.exact * 100 >= m.pages * exact && m.wrong * 100 <= m.pages * wrong, "{kind:?}: {m:?}");
    }
}
#[test]
fn a_page_with_no_panels_is_shown_whole() {
    for kind in [Kind::Splash, Kind::Blank, Kind::Words, Kind::Bare] {
        let m = marks(kind);
        assert!(m.wrong <= 1, "{kind:?}: {m:?}");
    }
}
#[test]
fn every_panel_is_on_the_page_and_has_a_size() {
    for kind in Kind::ALL {
        for seed in 0..6 {
            let found = look(&draw(kind, seed));
            assert!((0.0..=1.0).contains(&found.confidence) && found.panels.len() != 1);
            for p in found.panels {
                assert!(0.0 <= p.left && p.left < p.right && p.right <= 1.0, "{kind:?} {p:?}");
                assert!(0.0 <= p.top && p.top < p.bottom && p.bottom <= 1.0, "{kind:?} {p:?}");
            }
        }
    }
}
fn near(a: &Found, b: &Found) -> bool {
    let same = |a: f32, b: f32| (a - b).abs() < 0.01;
    let one = |a: &Panel, b: &Panel| {
        same(a.left, b.left) && same(a.top, b.top) && same(a.right, b.right) && same(a.bottom, b.bottom)
    };
    a.panels.len() == b.panels.len() && a.panels.iter().zip(&b.panels).all(|(a, b)| one(a, b))
}
#[test]
fn a_page_in_a_mirror_reads_the_same_the_other_way() {
    for kind in [Kind::Grid, Kind::Stack, Kind::Dark, Kind::Four, Kind::Pinwheel, Kind::Spread] {
        for seed in 0..6 {
            let mut page = draw(kind, seed);
            let mut before = look(&page);
            page.gray.chunks_exact_mut(page.wide).for_each(<[u8]>::reverse);
            page.right_to_left = !page.right_to_left;
            for p in &mut before.panels {
                (p.left, p.right) = (1.0 - p.right, 1.0 - p.left);
            }
            assert!(near(&before, &look(&page)), "{kind:?} {seed}");
        }
    }
}
#[test]
fn black_paper_is_as_good_as_white() {
    for kind in [Kind::Grid, Kind::Stack, Kind::Four, Kind::Spread] {
        for seed in 0..6 {
            let mut page = draw(kind, seed);
            let before = look(&page);
            page.gray.iter_mut().for_each(|d| *d = 255 - *d);
            assert!(near(&before, &look(&page)), "{kind:?} {seed}");
        }
    }
}
/// A picture can be broken, tiny, or not the size it says.
#[test]
fn nothing_odd_stops_it() {
    for (dots, wide, tall) in [
        (0, 0, 0),
        (1, 1, 1),
        (9, 3, 3),
        (10, 3, 3),
        (4, 0, 4),
        (900, 1, 900),
        (900, 900, 1),
        (4_096, 64, 64),
        (30_000, 3, 10_000),
    ] {
        for shade in [0u8, 127, 255] {
            assert_eq!(find(&vec![shade; dots], wide, tall, false).panels, []);
        }
        let checked: Vec<u8> = (0..dots).map(|n| if n % 7 < 3 { 0 } else { 255 }).collect();
        let _ = find(&checked, wide, tall, true);
    }
    assert_eq!(find(&[0; 4], usize::MAX, 2, false), Found::default());
}
#[test]
fn two_pages_in_one_picture_are_read_one_at_a_time() {
    let at = |left: f32, top: f32| Panel { left, top, right: left + 0.4, bottom: top + 0.4 };
    let (a, b, c, d) = (at(0.05, 0.05), at(0.05, 0.55), at(0.55, 0.05), at(0.55, 0.55));
    assert_eq!(in_order(&[d, c, b, a], 1.4, false), [a, b, c, d]);
    assert_eq!(in_order(&[a, b, c, d], 1.4, true), [c, d, a, b]);
    assert_eq!(in_order(&[d, c, b, a], 0.7, false), [a, c, b, d], "one page goes row by row");
}
/// A panel across both pages is read between what’s over it and what’s under it.
#[test]
fn a_panel_across_both_pages_splits_them() {
    let at = |left: f32, top: f32, right: f32| Panel { left, top, right, bottom: top + 0.2 };
    let over = [at(0.0, 0.0, 0.45), at(0.0, 0.25, 0.45), at(0.55, 0.0, 1.0), at(0.55, 0.25, 1.0)];
    let (across, last) = (at(0.0, 0.5, 1.0), at(0.0, 0.75, 1.0));
    let all = [over[0], over[1], over[2], over[3], across, last];
    let mut mixed = all;
    mixed.reverse();
    assert_eq!(in_order(&mixed, 1.4, false), all);
}
