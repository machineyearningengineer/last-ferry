//! A page as paper and ink.
use alloc::{vec, vec::Vec};

/// A dot this far from the paper’s shade is ink.
const INK: u8 = 24;

/// Part of a page, in dots. It stops just before `right` and `bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Block {
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) right: usize,
    pub(crate) bottom: usize,
}
impl Block {
    pub(crate) fn wide(&self) -> usize {
        self.right - self.left
    }
    pub(crate) fn tall(&self) -> usize {
        self.bottom - self.top
    }
    pub(crate) fn area(&self) -> usize {
        self.wide() * self.tall()
    }
    /// How many dots are in both.
    pub(crate) fn shared(&self, o: &Self) -> usize {
        let wide = self.right.min(o.right).saturating_sub(self.left.max(o.left));
        wide * self.bottom.min(o.bottom).saturating_sub(self.top.max(o.top))
    }
    /// The same part of a page turned on its side.
    pub(crate) fn turned(&self) -> Self {
        Self { left: self.top, top: self.left, right: self.bottom, bottom: self.right }
    }
}

/// Counts of ink, so asking how much is in any stretch of a row takes one step.
struct Rows {
    wide: usize,
    sums: Vec<u32>,
}
impl Rows {
    fn new(wide: usize, tall: usize, ink: impl Fn(usize, usize) -> bool) -> Self {
        let mut sums = Vec::with_capacity((wide + 1) * tall);
        for y in 0..tall {
            let mut sum = 0;
            sums.push(sum);
            for x in 0..wide {
                sum += u32::from(ink(x, y));
                sums.push(sum);
            }
        }
        Self { wide, sums }
    }
    fn ink(&self, y: usize, from: usize, to: usize) -> usize {
        let row = y * (self.wide + 1);
        (self.sums[row + to] - self.sums[row + from]) as usize
    }
}

/// A page, kept upright and on its side. One rule for gaps going across then finds the ones going down too.
pub(crate) struct Sheet {
    across: Rows,
    down: Rows,
}
impl Sheet {
    pub(crate) fn new(gray: &[u8], wide: usize, tall: usize, paper: u8) -> Self {
        let ink = |x: usize, y: usize| gray[y * wide + x].abs_diff(paper) > INK;
        Self { across: Rows::new(wide, tall, ink), down: Rows::new(tall, wide, |x, y| ink(y, x)) }
    }
    pub(crate) fn whole(&self) -> Block {
        Block { left: 0, top: 0, right: self.across.wide, bottom: self.down.wide }
    }
    /// How much ink is in a stretch of a row, or of a column on a turned page.
    pub(crate) fn ink(&self, turned: bool, y: usize, from: usize, to: usize) -> usize {
        if turned { self.down.ink(y, from, to) } else { self.across.ink(y, from, to) }
    }

    /// Lets the paper around a block run in as far as it can, then says what it couldn’t reach:
    /// where each piece is, and how many dots it has.
    pub(crate) fn pieces(&self, b: Block) -> Vec<(Block, usize)> {
        let (wide, tall) = (b.wide(), b.tall());
        let mut seen = vec![false; wide * tall];
        let mut next = Vec::new();
        let paper = |at: usize| self.ink(false, b.top + at / wide, b.left + at % wide, b.left + at % wide + 1) == 0;
        let mut spread = |seen: &mut Vec<bool>, start: usize, through: &dyn Fn(usize) -> bool| {
            let (mut found, mut count) = (Block { left: wide, top: tall, right: 0, bottom: 0 }, 0);
            seen[start] = true;
            next.push(start);
            while let Some(at) = next.pop() {
                let (x, y) = (at % wide, at / wide);
                count += 1;
                found.left = found.left.min(x);
                found.top = found.top.min(y);
                found.right = found.right.max(x + 1);
                found.bottom = found.bottom.max(y + 1);
                let beside = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < wide).then(|| at + 1),
                    (y > 0).then(|| at - wide),
                    (y + 1 < tall).then(|| at + wide),
                ];
                for to in beside.into_iter().flatten() {
                    if !seen[to] && through(to) {
                        seen[to] = true;
                        next.push(to);
                    }
                }
            }
            (found, count)
        };
        for at in 0..wide * tall {
            let edge = at < wide || at >= wide * (tall - 1) || at % wide == 0 || at % wide == wide - 1;
            if edge && !seen[at] && paper(at) {
                spread(&mut seen, at, &paper);
            }
        }
        let mut out = Vec::new();
        for at in 0..wide * tall {
            if !seen[at] {
                let (p, count) = spread(&mut seen, at, &|_| true);
                let p = Block {
                    left: p.left + b.left,
                    top: p.top + b.top,
                    right: p.right + b.left,
                    bottom: p.bottom + b.top,
                };
                out.push((p, count));
            }
        }
        out
    }
}
