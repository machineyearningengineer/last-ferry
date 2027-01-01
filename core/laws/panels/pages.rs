//! Comic pages drawn from a number, and where their panels really are.
//!
//! Nobody’s comics are in here. The same number always draws the same page. `Kind` is how the page is
//! laid out. Everything else, such as how thick the lines are and what’s in each panel, comes from the number.

use crate::ink::{Box4, Dice, Ink};

pub(crate) struct Page {
    pub(crate) gray: Vec<u8>,
    pub(crate) wide: usize,
    pub(crate) tall: usize,
    pub(crate) right_to_left: bool,
    /// Its panels, first to read first. None for a page that should be shown whole.
    pub(crate) truth: Vec<Box4>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Grid,
    Stack,
    Bleed,
    Dark,
    Dirty,
    Crossed,
    Leaning,
    Borderless,
    Four,
    Pinwheel,
    Spread,
    Strip,
    Inset,
    Overlap,
    Touching,
    Splash,
    Blank,
    Words,
    Bare,
}
use Kind::*;
impl Kind {
    pub(crate) const ALL: [Self; 19] = [
        Grid, Stack, Bleed, Dark, Dirty, Crossed, Leaning, Borderless, Four, Pinwheel, Spread, Strip, Inset, Overlap,
        Touching, Splash, Blank, Words, Bare,
    ];
}

/// Cuts a length into parts that aren’t all the same, with a gap between them.
fn parts(dice: &mut Dice, from: f32, to: f32, count: usize, gap: f32, uneven: f32) -> Vec<(f32, f32)> {
    let shares: Vec<f32> = (0..count).map(|_| dice.of(1.0, 1.0 + uneven)).collect();
    let (room, all) = (to - from - gap * (count - 1) as f32, shares.iter().sum::<f32>());
    let mut at = from;
    shares
        .iter()
        .map(|s| {
            let long = (room * s / all).round();
            let part = (at, at + long);
            at += long + gap;
            part
        })
        .collect()
}

/// Rows of panels inside a box, each row cut differently.
fn rows(dice: &mut Dice, b: Box4, counts: (usize, usize), most: usize, gap: (f32, f32)) -> Vec<Box4> {
    let count = dice.pick(counts.0, counts.1);
    let mut out = Vec::new();
    for (top, bottom) in parts(dice, b[1], b[3], count, gap.1, 0.8) {
        let across = dice.pick(1, most);
        for (left, right) in parts(dice, b[0], b[2], across, gap.0, 0.9) {
            out.push([left, top, right, bottom]);
        }
    }
    if out.len() < 2 { rows(dice, b, counts, most, gap) } else { out }
}

/// Draws one page.
pub(crate) fn draw(kind: Kind, seed: u64) -> Page {
    let mut dice = Dice(seed.wrapping_mul(1_000_003).wrapping_add(kind as u64 * 7_919));
    let dice = &mut dice;
    let right_to_left = dice.chance(0.5);
    let (wide, tall) = match kind {
        Spread => (1_800, 1_300),
        Strip => (800, dice.pick(5_000, 9_000)),
        _ => (900, dice.pick(1_260, 1_400)),
    };
    let (w, h) = (wide as f32, tall as f32);
    let paper = match kind {
        Dark => dice.of(0.0, 30.0),
        Dirty => dice.of(205.0, 240.0),
        _ => dice.of(246.0, 255.0),
    };
    let margin = dice.of(25.0, 70.0);
    let page = [margin, margin * 1.2, w - margin, h - margin * 1.3];
    let gap = dice.of(8.0, 26.0);
    let gaps = (gap, gap * dice.of(1.0, 2.0));
    let line = dice.of(2.0, 6.0).floor();
    let mut ink = Ink { gray: vec![paper as u8; wide * tall], wide, tall, lean: 0.0, loose: kind == Borderless };
    // Boxes here are in the order they’re read from left to right. A mirror makes the other direction.
    let mut boxes = match kind {
        Grid | Dark | Dirty | Crossed => rows(dice, page, (2, 4), 3, gaps),
        Borderless => rows(dice, page, (2, 3), 2, (gaps.0.max(18.0), gaps.1.max(20.0))),
        Leaning => {
            ink.lean = dice.of(0.02, 0.07) * if dice.chance(0.5) { 1.0 } else { -1.0 };
            let half = ink.lean.abs() * (page[2] - page[0]) / 2.0;
            let count = dice.pick(2, 4);
            let rows = parts(dice, page[1] + half, page[3] - half, count, gaps.1, 0.5);
            rows.iter().map(|(a, b)| [page[0], a - half, page[2], b + half]).collect()
        }
        Bleed => rows(dice, [0.0, 0.0, w, h], (2, 4), 3, gaps),
        Touching => rows(dice, page, (2, 3), 2, (-line, -line)),
        Overlap => {
            let all = rows(dice, page, (2, 3), 2, gaps);
            let over = dice.of(30.0, 70.0);
            all.into_iter()
                .enumerate()
                .map(|(n, b)| if n % 2 == 1 { [b[0] - over, b[1] - over, b[2], b[3]] } else { b })
                .collect()
        }
        Inset => {
            let mut all = rows(dice, page, (2, 3), 1, gaps);
            let b = all[0];
            let (iw, ih) = ((b[2] - b[0]) * dice.of(0.25, 0.4), (b[3] - b[1]) * dice.of(0.3, 0.45));
            all.insert(1, [b[2] - iw - 20.0, b[3] - ih - 20.0, b[2] - 20.0, b[3] - 20.0]);
            all
        }
        Stack => {
            let split = page[0] + (page[2] - page[0]) * dice.of(0.35, 0.65);
            let foot = page[1] + (page[3] - page[1]) * dice.of(0.6, 0.8);
            let tall_first = dice.chance(0.5);
            let (a, b) = ([page[0], page[1], split, foot], [split + gaps.0, page[1], page[2], foot]);
            let (one, many) = if tall_first { (a, b) } else { (b, a) };
            let count = dice.pick(2, 3);
            let mut all: Vec<Box4> = parts(dice, many[1], many[3], count, gaps.1, 0.6)
                .into_iter()
                .map(|(t, e)| [many[0], t, many[2], e])
                .collect();
            if tall_first {
                all.insert(0, one)
            } else {
                all.push(one)
            }
            all.push([page[0], foot + gaps.1, page[2], page[3]]);
            all
        }
        Four => {
            let middle = gaps.1 * dice.of(1.8, 3.0);
            let half = (page[2] - page[0] - middle) / 2.0;
            let down = parts(dice, page[1], page[3], 4, gaps.1, 0.0);
            let column = |x: f32| down.iter().map(move |(t, b)| [x, *t, x + half, *b]);
            column(page[0]).chain(column(page[0] + half + middle)).collect()
        }
        Pinwheel => {
            let (x1, x2) = (
                page[0] + (page[2] - page[0]) * dice.of(0.28, 0.38),
                page[0] + (page[2] - page[0]) * dice.of(0.62, 0.72),
            );
            let (y1, y2) = (
                page[1] + (page[3] - page[1]) * dice.of(0.28, 0.38),
                page[1] + (page[3] - page[1]) * dice.of(0.62, 0.72),
            );
            let g = gap;
            vec![
                [page[0], page[1], x2, y1],
                [x2 + g, page[1], page[2], y2],
                [page[0], y1 + g, x1, page[3]],
                [x1 + g, y1 + g, x2, y2],
                [x1 + g, y2 + g, page[2], page[3]],
            ]
        }
        Spread => {
            let inner = w / 2.0 - dice.of(20.0, 60.0);
            let counts = dice.pick(2, 4);
            // The gaps between rows line up across both pages, so reading straight across is the easy mistake.
            let down = parts(dice, page[1], page[3], counts, gaps.1, 0.5);
            let mut all = Vec::new();
            for from in [page[0], w - inner] {
                for &(top, bottom) in &down {
                    let across = dice.pick(1, 2);
                    for (left, right) in parts(dice, from, from + inner - page[0], across, gaps.0, 0.6) {
                        all.push([left, top, right, bottom]);
                    }
                }
            }
            all
        }
        Strip => {
            let count = tall / 1_100 + 2;
            let gap = dice.of(40.0, 180.0);
            let side = if dice.chance(0.5) { 0.0 } else { 40.0 };
            parts(dice, 60.0, h - 60.0, count, gap, 1.0).into_iter().map(|(t, b)| [side, t, w - side, b]).collect()
        }
        Splash => {
            ink.panel(dice, [0.0, 0.0, w, h], 0.0, paper);
            let y = h * dice.of(0.05, 0.75);
            ink.words(dice, [w * 0.1, y, w * 0.9, y + 130.0], 100.0, 250.0);
            vec![]
        }
        Blank => {
            if dice.chance(0.6) {
                ink.words(dice, [w * 0.47, h * 0.96, w * 0.52, h * 0.985], 14.0, 40.0);
            }
            vec![]
        }
        Words => {
            let mut y = page[1] + 20.0;
            let high = dice.of(13.0, 22.0);
            while y < page[3] - 120.0 {
                let long = high * 1.7 * dice.pick(2, 9) as f32;
                ink.words(dice, [page[0] + 30.0, y, page[2] - 30.0, (y + long + 2.0).min(page[3])], high, 20.0);
                y += long + high * dice.of(1.0, 4.0);
            }
            vec![]
        }
        // One drawing with bare paper round it, and a few words.
        Bare => {
            for _ in 0..dice.pick(1, 3) {
                let (x, y) = (w * dice.of(0.3, 0.7), h * dice.of(0.25, 0.75));
                let tone = dice.of(20.0, 200.0);
                ink.round(x, y, w * dice.of(0.1, 0.28), h * dice.of(0.06, 0.2), page, |deep| {
                    Some(if deep < 0.04 { 5.0 } else { tone })
                });
            }
            if dice.chance(0.7) {
                let y = h * dice.of(0.1, 0.85);
                ink.words(dice, [w * 0.3, y, w * 0.7, y + 70.0], 20.0, 20.0);
            }
            vec![]
        }
    };
    if right_to_left {
        for b in &mut boxes {
            (b[0], b[2]) = (w - b[2], w - b[0]);
        }
    }
    for b in &boxes {
        let bare = kind == Borderless && dice.chance(0.6)
            || kind == Bleed && dice.chance(0.3)
            || kind == Strip && dice.chance(0.5);
        ink.panel(dice, *b, if bare { 0.0 } else { line }, paper);
    }
    if kind == Crossed {
        // Bubbles and arms that reach over a gap.
        for _ in 0..dice.pick(1, 3) {
            let b = boxes[dice.pick(0, boxes.len() - 1)];
            let (x, y) = (dice.of(b[0] + 60.0, b[2] - 60.0), b[3] + gaps.1 / 2.0);
            if dice.chance(0.6) {
                let (rx, ry) = (dice.of(45.0, 80.0), dice.of(30.0, 50.0));
                ink.bubble(dice, x, y, rx, ry);
            } else {
                let all = [0.0, 0.0, w, h];
                ink.round(x, y, dice.of(20.0, 60.0), dice.of(40.0, 90.0), all, |deep| {
                    Some(if deep < 0.1 { 5.0 } else { 120.0 })
                });
            }
        }
    }
    if matches!(kind, Dirty | Grid | Crossed) {
        // Scans and squeezed pictures aren’t clean.
        let most = if kind == Dirty { 30 } else { 6 };
        for d in &mut ink.gray {
            let noise = (dice.next() % (most * 2 + 1)) as i32 - most as i32;
            *d = (i32::from(*d) + noise).clamp(0, 255) as u8;
        }
    }
    Page { gray: ink.gray, wide, tall, right_to_left, truth: boxes }
}
