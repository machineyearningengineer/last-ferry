//! Which parts of a page are panels, and which to read first.
//!
//! It looks for the gaps between panels, the way people have since recursive X-Y cuts: a gap is a
//! band of paper with drawing along both sides. It needs no model, no network and no clock. The same
//! page always gives the same answer. When it isn’t sure, it says so, and the page is shown whole.
#![no_std]
extern crate alloc;
mod cut;
mod order;
mod sheet;

use alloc::{vec, vec::Vec};
pub use order::in_order;
use sheet::{Block, Sheet};

/// Where a panel is. Each number is a share of the page, from 0 at its left or top to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    /// Its left side.
    pub left: f32,
    /// Its top.
    pub top: f32,
    /// Its right side.
    pub right: f32,
    /// Its bottom.
    pub bottom: f32,
}

/// What was found on a page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The panels, first to read first. Empty when there’s nothing to step through.
    pub panels: Vec<Panel>,
    /// How sure it is, from 0 to 1. It’s as sure as its most doubtful gap.
    pub confidence: f32,
}

/// At least this sure, or show the whole page. Chosen from the scores in `research/panels`.
pub const SURE: f32 = 0.5;

/// Pages are shrunk until their short side is this many dots. Chosen from the same scores.
const SIDE: usize = 400;

impl Found {
    /// The panels to step through. None means show the whole page.
    #[must_use]
    pub fn sure(&self) -> &[Panel] {
        if self.confidence >= SURE { &self.panels } else { &[] }
    }
}

/// Finds a page’s panels. `gray` is one byte for each dot, 0 for black, a row at a time from the top.
///
/// Any size will do: a big page is shrunk here, so everybody’s page is shrunk the same way.
/// A picture with no dots, or the wrong number of them, has no panels.
#[must_use]
pub fn find(gray: &[u8], width: usize, height: usize, right_to_left: bool) -> Found {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(gray.len()) {
        return Found::default();
    }
    let small = shrink(gray, width, height);
    let (gray, width, height) = small.as_ref().map_or((gray, width, height), |(g, w, h)| (g.as_slice(), *w, *h));
    let mut best = Found::default();
    for paper in papers(gray, width) {
        let (blocks, confidence) = cut::panels(&Sheet::new(gray, width, height, paper));
        let better =
            confidence > best.confidence || (confidence == best.confidence && blocks.len() > best.panels.len());
        if blocks.len() > 1 && better {
            best = Found { panels: blocks.iter().map(|b| share(*b, width, height)).collect(), confidence };
        }
    }
    best.panels = in_order(&best.panels, width as f32 / height as f32, right_to_left);
    best
}

fn share(b: Block, width: usize, height: usize) -> Panel {
    let (w, h) = (width as f32, height as f32);
    Panel { left: b.left as f32 / w, top: b.top as f32 / h, right: b.right as f32 / w, bottom: b.bottom as f32 / h }
}

/// Each new dot is the average of the ones it covers, so a thin gap fades but never vanishes.
fn shrink(gray: &[u8], width: usize, height: usize) -> Option<(Vec<u8>, usize, usize)> {
    let short = width.min(height);
    if short <= SIDE {
        return None;
    }
    let (w, h) = ((width * SIDE / short).max(1), (height * SIDE / short).max(1));
    let mut out = Vec::with_capacity(w * h);
    let (mut sums, mut row) = (vec![0u32; w], 0);
    let ends: Vec<usize> = (1..=w).map(|x| x * width / w).collect();
    for y in 1..=h {
        let until = y * height / h;
        let rows = until - row;
        sums.fill(0);
        for line in gray.chunks_exact(width).skip(row).take(rows) {
            let mut from = 0;
            for (sum, &end) in sums.iter_mut().zip(&ends) {
                *sum += line[from..end].iter().map(|&d| u32::from(d)).sum::<u32>();
                from = end;
            }
        }
        let mut from = 0;
        for (&sum, &end) in sums.iter().zip(&ends) {
            out.push((sum / ((end - from) * rows) as u32) as u8);
            from = end;
        }
        row = until;
    }
    Some((out, w, h))
}

/// The shades that could be paper: the commonest light one, the commonest dark one, and the commonest at the page’s edge.
fn papers(gray: &[u8], width: usize) -> Vec<u8> {
    let (mut all, mut edge) = ([0u32; 256], [0u32; 256]);
    let rows = gray.len() / width;
    for (y, line) in gray.chunks_exact(width).enumerate() {
        for &d in line {
            all[usize::from(d)] += 1;
        }
        let ends = if y == 0 || y + 1 == rows { line } else { &line[..1] };
        for &d in ends.iter().chain(&line[width - 1..]) {
            edge[usize::from(d)] += 1;
        }
    }
    let common = |counts: &[u32; 256], from: usize, to: usize| {
        let near = |c: usize| counts[c.saturating_sub(4).max(from)..(c + 5).min(to)].iter().sum::<u32>();
        (from..to).max_by_key(|&c| (near(c), c.abs_diff(128))).unwrap_or(from) as u8
    };
    let mut out = vec![common(&all, 128, 256), common(&all, 0, 128)];
    let third = common(&edge, 0, 256);
    if out.iter().all(|p| p.abs_diff(third) > 8) {
        out.push(third);
    }
    out
}
