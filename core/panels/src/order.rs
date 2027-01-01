//! Which panel comes first.
use crate::Panel;
use alloc::{vec, vec::Vec};

/// Two panels may overlap by this much of the smaller one and still count as one after the other.
const SLACK: f32 = 0.2;
/// Columns are read first when the space between them is this many times the space between rows.
const COLUMNS: f32 = 1.4;
/// A picture this much wider than it’s tall is two pages side by side.
const SPREAD: f32 = 1.15;

/// Puts panels in reading order. `shape` is the page’s width divided by its height.
///
/// Rows go from the top, and each is read from the side the book starts at. Strips of four side by side go
/// a column at a time, and two pages in one picture go a page at a time.
#[must_use]
pub fn in_order(panels: &[Panel], shape: f32, right_to_left: bool) -> Vec<Panel> {
    // From right to left is from left to right in a mirror.
    let flip = |p: &Panel| if right_to_left { Panel { left: 1.0 - p.right, right: 1.0 - p.left, ..*p } } else { *p };
    let mut all: Vec<(Panel, Panel)> = panels.iter().map(|p| (flip(p), *p)).collect();
    all.sort_by(|(a, _), (b, _)| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)));
    let mut out = Vec::with_capacity(all.len());
    // Whatever’s read first goes on last, so it comes off first.
    let mut left = vec![all];
    while let Some(group) = left.pop() {
        if group.len() < 2 {
            out.extend(group.into_iter().map(|(_, p)| p));
            continue;
        }
        match split(&group, shape) {
            Some((first, rest)) => left.extend([rest, first]),
            None => out.extend(one_by_one(group)),
        }
    }
    out
}

type Group = Vec<(Panel, Panel)>;

/// The part to read first, and the rest. None when no cut goes straight through.
fn split(group: &[(Panel, Panel)], shape: f32) -> Option<(Group, Group)> {
    let halves = |first: &dyn Fn(&Panel) -> bool| Some(group.iter().partition(|(p, _)| first(p)));
    if shape > SPREAD {
        let middle = |p: &Panel| (p.left + p.right) / 2.0 < 0.5;
        let over = |p: &Panel| (0.5 - p.left).min(p.right - 0.5) > SLACK * (p.right - p.left);
        match group.iter().find(|(p, _)| over(p)).copied() {
            None if group.iter().any(|(p, _)| middle(p)) && !group.iter().all(|(p, _)| middle(p)) => {
                return halves(&middle);
            }
            None => {}
            // One panel goes across both pages. Everything over it comes first, then it, then the rest.
            Some((across, _)) => {
                let above = |p: &Panel| (p.top + p.bottom) / 2.0 < across.top;
                if group.iter().any(|(p, _)| above(p)) {
                    return halves(&above);
                }
                let (first, rest): (Group, Group) = group.iter().partition(|(p, _)| *p == across);
                if !rest.is_empty() && rest.iter().all(|(p, _)| (p.top + p.bottom) / 2.0 > across.bottom) {
                    return Some((first, rest));
                }
            }
        }
    }
    let rows = gap(group, |p| (p.top, p.bottom));
    let columns = gap(group, |p| (p.left, p.right));
    let many = |at: f32| {
        let before = group.iter().filter(|(p, _)| (p.left + p.right) / 2.0 < at).count();
        before > 2 && group.len() - before > 2
    };
    match (rows, columns) {
        (Some((row, _)), Some((column, at))) if column * shape > row * COLUMNS && many(at) => {
            halves(&|p| (p.left + p.right) / 2.0 < at)
        }
        (Some((_, at)), _) => halves(&|p| (p.top + p.bottom) / 2.0 < at),
        (None, Some((_, at))) => halves(&|p| (p.left + p.right) / 2.0 < at),
        (None, None) => None,
    }
}

/// The widest place to cut a group in two: how wide it is, and where its middle is.
fn gap(group: &[(Panel, Panel)], side: impl Fn(&Panel) -> (f32, f32)) -> Option<(f32, f32)> {
    let mut sides: Vec<(f32, f32)> = group.iter().map(|(p, _)| side(p)).collect();
    sides.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    let mut best: Option<(f32, f32)> = None;
    for at in 1..sides.len() {
        let (before, after) = sides.split_at(at);
        let end = before.iter().map(|s| s.1).fold(0.0, f32::max);
        let start = after.iter().map(|s| s.0).fold(1.0, f32::min);
        let least = sides.iter().map(|s| s.1 - s.0).fold(1.0, f32::min);
        // The cut has to fall between the middles too, or it wouldn’t divide them.
        let at = (end + start) / 2.0;
        let between = before.iter().all(|s| (s.0 + s.1) / 2.0 < at) && after.iter().all(|s| (s.0 + s.1) / 2.0 >= at);
        if start - end > -SLACK * least && between && best.is_none_or(|(wide, _)| start - end > wide) {
            best = Some((start - end, at));
        }
    }
    best
}

/// Takes the first panel with nothing left over it, starting from the top, until they’re all taken.
fn one_by_one(mut group: Group) -> Vec<Panel> {
    let over = |a: &Panel, b: &Panel| {
        let shared = a.right.min(b.right) - a.left.max(b.left);
        shared > SLACK * (b.right - b.left).min(a.right - a.left) && (a.top + a.bottom) < (b.top + b.bottom)
    };
    let mut out = Vec::with_capacity(group.len());
    while !group.is_empty() {
        let free = |b: &Panel| !group.iter().any(|(a, _)| a != b && over(a, b));
        let first = (0..group.len()).filter(|&n| free(&group[n].0)).min_by(|&a, &b| {
            let (a, b) = (group[a].0, group[b].0);
            let level = (a.top - b.top).abs() < SLACK * (a.bottom - a.top).min(b.bottom - b.top);
            if level { a.left.total_cmp(&b.left) } else { a.top.total_cmp(&b.top) }
        });
        out.push(group.remove(first.unwrap_or(0)).1);
    }
    out
}
