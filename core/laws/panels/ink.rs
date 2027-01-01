//! Drawing pretend panels: something in each one, and how it’s all decided by a number.

/// A repeatable stream of numbers.
pub(crate) struct Dice(pub(crate) u64);
impl Dice {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub(crate) fn of(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * (self.next() % 10_000) as f32 / 10_000.0
    }
    pub(crate) fn pick(&mut self, from: usize, to: usize) -> usize {
        from + self.next() as usize % (to - from + 1)
    }
    pub(crate) fn chance(&mut self, of: f32) -> bool {
        self.of(0.0, 1.0) < of
    }
}

/// Left, top, right and bottom, in dots.
pub(crate) type Box4 = [f32; 4];

pub(crate) struct Ink {
    pub(crate) gray: Vec<u8>,
    pub(crate) wide: usize,
    pub(crate) tall: usize,
    /// How far a dot moves down for each dot across, so gaps lean.
    pub(crate) lean: f32,
    /// Some panels are only a drawing on the paper.
    pub(crate) loose: bool,
}
impl Ink {
    pub(crate) fn dot(&mut self, x: f32, y: f32, shade: f32) {
        if x >= 0.0 && y >= 0.0 && (x as usize) < self.wide && (y as usize) < self.tall {
            self.gray[y as usize * self.wide + x as usize] = shade.clamp(0.0, 255.0) as u8;
        }
    }
    pub(crate) fn round(&mut self, x: f32, y: f32, rx: f32, ry: f32, within: Box4, shade: impl Fn(f32) -> Option<f32>) {
        for py in (y - ry).max(within[1]) as usize..(y + ry).min(within[3]).max(0.0) as usize {
            for px in (x - rx).max(within[0]) as usize..(x + rx).min(within[2]).max(0.0) as usize {
                let far = ((px as f32 - x) / rx).powi(2) + ((py as f32 - y) / ry).powi(2);
                if let Some(shade) = (far <= 1.0).then(|| shade(1.0 - far.sqrt())).flatten() {
                    self.dot(px as f32, py as f32, shade);
                }
            }
        }
    }
    pub(crate) fn stroke(&mut self, a: (f32, f32), b: (f32, f32), thick: f32, shade: f32, within: Box4) {
        let long = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1.0);
        for n in 0..=long as usize {
            let t = n as f32 / long;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            for dy in 0..thick as usize {
                for dx in 0..thick as usize {
                    let (x, y) = (x + dx as f32, y + dy as f32);
                    if x >= within[0] && x < within[2] && y >= within[1] && y < within[3] {
                        self.dot(x, y, shade);
                    }
                }
            }
        }
    }
    /// Lines of pretend writing.
    pub(crate) fn words(&mut self, dice: &mut Dice, b: Box4, high: f32, shade: f32) {
        let mut y = b[1];
        while y + high < b[3] {
            let end = if dice.chance(0.2) { b[0] + (b[2] - b[0]) * dice.of(0.3, 0.9) } else { b[2] };
            let mut x = b[0];
            while x < end {
                let long = high * dice.of(0.3, 0.6);
                if dice.chance(0.84) {
                    self.stroke((x, y), (x + long * 0.3, y + high), (high / 6.0).max(1.5), shade, b);
                    self.stroke(
                        (x, y + high * dice.of(0.0, 1.0)),
                        (x + long, y + high * 0.5),
                        (high / 6.0).max(1.5),
                        shade,
                        b,
                    );
                }
                x += long + high * 0.2;
            }
            y += high * 1.7;
        }
    }
    pub(crate) fn bubble(&mut self, dice: &mut Dice, x: f32, y: f32, rx: f32, ry: f32) {
        let all = [0.0, 0.0, self.wide as f32, self.tall as f32];
        let line = 3.0 / rx.min(ry);
        self.round(x, y, rx, ry, all, |deep| Some(if deep < line { 10.0 } else { 252.0 }));
        self.words(dice, [x - rx * 0.6, y - ry * 0.55, x + rx * 0.6, y + ry * 0.6], 11.0, 20.0);
    }
    /// A panel with something in it. `line` is how thick its border is, and 0 is none.
    pub(crate) fn panel(&mut self, dice: &mut Dice, b: Box4, line: f32, paper: f32) {
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let bare = line == 0.0;
        // A panel with no border may have nothing behind the drawing either.
        let empty = bare && self.loose && dice.chance(0.4);
        let style = if bare { dice.pick(1, 4) } else { dice.pick(0, 5) };
        let (base, other) = (dice.of(95.0, 250.0), dice.of(20.0, 250.0));
        let border = if paper < 128.0 { 245.0 } else { 8.0 };
        for y in b[1].max(0.0) as usize..(b[3].max(0.0) as usize).min(self.tall) {
            for x in b[0].max(0.0) as usize..(b[2].max(0.0) as usize).min(self.wide) {
                let (fx, fy) = (x as f32, y as f32);
                // A leaning panel’s top and bottom go down by the same amount from one side to the other.
                let drop = self.lean.abs() * w;
                let across = if self.lean < 0.0 { b[2] - fx } else { fx - b[0] } / w;
                let (top, bottom) = (b[1] + drop * across, b[3] - drop * (1.0 - across));
                if fy < top || fy >= bottom {
                    continue;
                }
                let edge = (fx - b[0]).min(b[2] - 1.0 - fx).min(fy - top).min(bottom - 1.0 - fy);
                let t = (fy - b[1]) / h;
                let shade = match style {
                    _ if empty => paper,
                    _ if edge < line => border,
                    0 => 250.0,
                    1 => base * (1.0 - t) + other * t,
                    2 => {
                        if (x / 3 + y / 3) % 2 == 0 {
                            40.0
                        } else {
                            base
                        }
                    }
                    3 => {
                        if t > 0.55 {
                            other.min(150.0)
                        } else {
                            base.min(200.0)
                        }
                    }
                    4 => other.min(120.0),
                    _ => {
                        if (x + y * 2) % 23 < 4 {
                            30.0
                        } else {
                            248.0
                        }
                    }
                };
                self.dot(fx, fy, shade);
            }
        }
        let inside = [b[0] + line, b[1] + line, b[2] - line, b[3] - line];
        let inside = [
            inside[0],
            inside[1] + self.lean.abs() * self.wide as f32,
            inside[2],
            inside[3] - self.lean.abs() * self.wide as f32,
        ];
        for _ in 0..dice.pick(1, 3) {
            let (x, y) = (b[0] + w * dice.of(0.15, 0.85), b[1] + h * dice.of(0.3, 1.0));
            let (rx, ry, tone) = (w * dice.of(0.1, 0.3), h * dice.of(0.15, 0.45), dice.of(0.0, 235.0));
            self.round(x, y, rx, ry, inside, |deep| Some(if deep < 0.05 { 5.0 } else { tone }));
        }
        for _ in 0..dice.pick(2, 9) {
            let mut at = || (b[0] + w * dice.of(0.0, 1.0), b[1] + h * dice.of(0.0, 1.0));
            let (from, to) = (at(), at());
            self.stroke(from, to, dice.of(1.0, 5.0), 10.0, inside);
        }
        if w > 130.0 && h > 110.0 && dice.chance(0.6) {
            let (rx, ry) = ((w * 0.2).clamp(45.0, 110.0), (h * 0.18).clamp(35.0, 75.0));
            let (x, y) = (
                dice.of(b[0] + rx + 6.0, b[2] - rx - 6.0),
                dice.of(inside[1] + ry + 4.0, (inside[3] - ry - 4.0).max(inside[1] + ry + 5.0)),
            );
            self.bubble(dice, x, y, rx, ry);
        }
    }
}
