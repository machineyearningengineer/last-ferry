//! Cutting a page along its gaps.
use crate::sheet::{Block, Sheet};
use alloc::{vec, vec::Vec};

/// A gap scoring less than this isn’t one.
const GAP: f32 = 0.4;
/// How much of a gap may have something drawn over it, such as a speech bubble. Each is tried.
const CROSSED: [f32; 3] = [0.02, 0.1, 0.25];

/// A round drawing fills 0.79 of its box, so panels have to fill more.
const SOLID: f32 = 0.8;

struct Gap {
    from: usize,
    to: usize,
    turned: bool,
    score: f32,
}

/// The panels on a sheet, in no order, and how sure that is.
pub(crate) fn panels(sheet: &Sheet) -> (Vec<Block>, f32) {
    let whole = sheet.whole();
    let unit = whole.wide().min(whole.tall());
    // The smallest panel worth stopping at.
    let least = (unit / 14).max(4);
    let (mut out, mut straight, mut sure) = (Vec::new(), Vec::new(), 1.0f32);
    let mut left = vec![whole];
    while let Some(block) = left.pop() {
        let Some(block) = trim(sheet, block) else { continue };
        if block.wide() < least || block.tall() < least {
            continue;
        }
        let across = gaps(sheet, block, false, unit, least);
        let down = gaps(sheet, block.turned(), true, unit, least);
        let best = across.into_iter().chain(down).max_by(|a, b| a.score.total_cmp(&b.score));
        if let Some(gap) = best {
            if gap.score >= GAP {
                sure = sure.min(gap.score);
                let (mut a, mut b) = if gap.turned { (block.turned(), block.turned()) } else { (block, block) };
                (a.bottom, b.top) = (gap.from, gap.to);
                left.extend(if gap.turned { [a.turned(), b.turned()] } else { [a, b] });
                continue;
            }
            // Something here nearly looked like a gap, so there may be two panels in this one.
            sure = sure.min(1.0 - gap.score);
        }
        if let Some((pieces, score)) = leaning(sheet, block, least) {
            straight.extend(pieces.iter().map(|_| score));
            out.extend(pieces);
        } else if block.area() >= least * least * 3 {
            straight.push(sides(sheet, block, near(unit)));
            out.push(block);
        }
    }
    // Drawings on bare paper have gaps between them too. Panels have straight sides.
    let straight = straight.iter().sum::<f32>() / out.len().max(1) as f32;
    (out, sure.min(straight))
}

/// How close to a gap counts as beside it.
fn near(unit: usize) -> usize {
    (unit / 100).max(2)
}

/// How much of a block’s barest side has drawing along it.
fn sides(sheet: &Sheet, b: Block, near: usize) -> f32 {
    let one = |b: Block, turned: bool| {
        let along = |from: usize, to: usize| {
            (b.left..b.right).filter(|&x| sheet.ink(!turned, x, from, to) > 0).count() as f32 / b.wide() as f32
        };
        along(b.top, b.top + near).min(along(b.bottom - near, b.bottom))
    };
    one(b, false).min(one(b.turned(), true))
}

/// Takes the empty paper off all four sides.
fn trim(sheet: &Sheet, mut b: Block) -> Option<Block> {
    for turned in [false, true, false] {
        let mut t = if turned { b.turned() } else { b };
        let inked = |y: usize| sheet.ink(turned, y, t.left, t.right) * 50 > t.wide();
        let (top, bottom) = ((t.top..t.bottom).find(|&y| inked(y))?, (t.top..t.bottom).rfind(|&y| inked(y))? + 1);
        (t.top, t.bottom) = (top, bottom);
        b = if turned { t.turned() } else { t };
    }
    Some(b)
}

/// Every band of paper going across a block that could be a gap.
fn gaps(sheet: &Sheet, b: Block, turned: bool, unit: usize, least: usize) -> Vec<Gap> {
    // Any thinner, and it’s a line somebody drew.
    let (wide, near, thin) = (b.wide(), near(unit), (unit / 130).max(2));
    let mut out = Vec::new();
    if b.tall() < least * 2 || wide < least {
        return out;
    }
    let rows: Vec<usize> = (b.top..b.bottom).map(|y| sheet.ink(turned, y, b.left, b.right)).collect();
    // How much of one side of a gap has drawing right beside it.
    let beside = |from: usize, to: usize| {
        (b.left..b.right).filter(|&x| sheet.ink(!turned, x, from, to) > 0).count() as f32 / wide as f32
    };
    for crossed in CROSSED {
        let most = (crossed * wide as f32) as usize;
        let mut at = 0;
        while at < rows.len() {
            let long = rows[at..].iter().take_while(|&&ink| ink <= most).count();
            let (from, to) = (b.top + at, b.top + at + long);
            at += long + 1;
            if long < thin || from < b.top + least || to + least > b.bottom {
                continue;
            }
            let ink: usize = rows[from - b.top..to - b.top].iter().sum();
            let clean = 1.0 - ink as f32 / (long * wide) as f32;
            // A gap runs out to the paper at both ends. An empty part of a panel stops at the panel’s own lines.
            let shut = |x: usize| (x..x + near).filter(|&x| sheet.ink(!turned, x, from, to) * 2 > long).count() > 0;
            let ends = if shut(b.left) || shut(b.right - near) { 0.5 } else { 1.0 };
            let score = clean * clean * ends * beside(from - near, from).min(beside(to, to + near));
            out.push(Gap { from, to, turned, score });
        }
    }
    out
}

/// Panels whose gaps lean, or don’t go straight through. Paper runs between them, so each is a piece of its own.
fn leaning(sheet: &Sheet, block: Block, least: usize) -> Option<(Vec<Block>, f32)> {
    let mut pieces: Vec<(Block, usize)> = sheet.pieces(block);
    pieces.retain(|(b, _)| b.wide() >= least && b.tall() >= least && b.area() >= least * least * 3);
    let dots: usize = pieces.iter().map(|(_, dots)| dots).sum();
    let mixed = |a: &Block, b: &Block| a != b && a.shared(b) * 4 > a.area().min(b.area());
    let apart = !pieces.iter().any(|(a, _)| pieces.iter().any(|(b, _)| mixed(a, b)));
    // Panels fill the page between them, and each fills its own box. Loose drawing on bare paper does neither.
    let solid = pieces.iter().map(|(b, dots)| *dots as f32 / b.area() as f32).fold(1.0, f32::min);
    let yes = pieces.len() > 1 && apart && solid > SOLID && dots * 3 > block.area() * 2;
    yes.then(|| (pieces.into_iter().map(|(b, _)| b).collect(), solid))
}
