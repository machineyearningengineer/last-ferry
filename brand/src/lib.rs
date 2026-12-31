//! What Ferry looks like, and what a theme means. The app, the web page and the site all get their colours from here, so
//! nothing else works out a colour or decides whether one is allowed.
mod colour;
mod theme;

pub use theme::{Lettering, Theme, Worn};

use colour::{apart, contrast};
use serde::Deserialize;
use std::collections::BTreeMap;

/// A colour for each job, such as `ink` or `lamp`.
pub type Side = BTreeMap<String, String>;

/// One way to move. `curve` is a cubic Bézier, as CSS and Core Animation both write it.
#[derive(Deserialize)]
pub struct Move {
    /// How long it takes, in thousandths of a second.
    pub time: u32,
    /// Its two handles.
    pub curve: [f64; 4],
    /// What it tells you happened.
    pub says: String,
    /// How it goes.
    #[serde(rename = "for")]
    pub job: String,
}
impl Move {
    /// The way a screen writes it.
    #[must_use]
    pub fn css(&self) -> String {
        let [a, b, c, d] = self.curve;
        format!("cubic-bezier({a}, {b}, {c}, {d})")
    }
}

/// `brand/look.json`: every colour, size and corner, and what has to be true of them.
#[derive(Deserialize)]
pub struct Look {
    /// Each colour's name is its job. These names never change, because people's themes use them.
    pub colour: BTreeMap<String, Colour>,
    /// What the sea, the lamp and the paper are painted with. A theme doesn't change them, and a screen can't use them.
    #[serde(default)]
    pub scene: BTreeMap<String, Colour>,
    /// Words, then what's behind them. They have to be readable.
    pub reads: Vec<(String, String)>,
    /// Two that mean different things, so nobody may make them look the same.
    #[serde(default)]
    pub apart: Vec<(String, String)>,
    /// Sizes of lettering.
    pub words: BTreeMap<String, Words>,
    /// How round things are.
    pub corner: BTreeMap<String, u32>,
    /// Every gap there may be between things, and when to use it.
    #[serde(default)]
    pub room: BTreeMap<u32, String>,
    /// How long a movement may take or wait, in thousandths of a second, and when to use it.
    #[serde(default)]
    pub pace: BTreeMap<u32, String>,
    /// The ways something moves. Each means one thing, so you can tell what happened from how it went.
    #[serde(default)]
    pub moves: BTreeMap<String, Move>,
    /// The smallest thing to press.
    pub touch: u32,
    /// What Apple calls it, if it has one. Everywhere else it's `app/assets/icons/NAME.svg`.
    #[serde(default)]
    pub icons: BTreeMap<String, Option<String>>,
}
/// One colour, by day and by night.
#[derive(Deserialize)]
pub struct Colour {
    /// By day.
    pub light: String,
    /// By night.
    pub dark: String,
    /// What it's for.
    #[serde(rename = "for", default)]
    pub job: String,
}
/// One size of lettering.
#[derive(Deserialize)]
pub struct Words {
    /// In points.
    pub size: u32,
    /// How tall a line is, compared with the words.
    pub line: f64,
    /// How bold.
    pub weight: u32,
    /// What it's for.
    #[serde(rename = "for", default)]
    pub job: String,
}

/// What a thumb needs to hit something, and what weak eyes need to read it.
const TOUCH: u32 = 44;
const SMALLEST: u32 = 15;
const CONTRAST: f64 = 4.5;
/// How different two colours have to be before nobody mixes them up. Black and white are 1 apart.
const APART: f64 = 0.1;

impl Look {
    /// Reads it, and refuses one that breaks its own rules.
    pub fn read(json: &str) -> Result<Look, String> {
        let look: Look = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if look.touch < TOUCH {
            return Err(format!("touch is {}. A thumb needs {TOUCH}", look.touch));
        }
        if let Some((name, w)) = look.words.iter().find(|(_, w)| w.size < SMALLEST) {
            return Err(format!("“{name}” is {}. Nothing is smaller than {SMALLEST}", w.size));
        }
        look.fair(&look.side(false))?;
        look.fair(&look.side(true))?;
        Ok(look)
    }
    /// The look Ferry comes with.
    pub fn ours() -> Result<Look, String> {
        Look::read(include_str!("../look.json"))
    }
    fn side(&self, dark: bool) -> Side {
        let pick = |c: &Colour| if dark { c.dark.clone() } else { c.light.clone() };
        self.colour.iter().map(|(name, c)| (name.clone(), pick(c))).collect()
    }
    /// The one rule about colours, for ours and for anybody's: words can be read, and marks can be told apart.
    fn fair(&self, side: &Side) -> Result<(), String> {
        let find = |name: &String| side.get(name).ok_or(format!("there's no colour “{name}”"));
        let odd = |a: &str, b: &str| format!("{a} or {b} isn't like #0e1b1e");
        for (words, behind) in &self.reads {
            let (w, b) = (find(words)?, find(behind)?);
            let c = contrast(w, b).ok_or_else(|| odd(w, b))?;
            if c < CONTRAST {
                // Cut, not rounded, so a colour that just misses never says 4.5.
                let c = (c * 10.0).floor() / 10.0;
                return Err(format!("{words} on {behind} is {c:.1} to 1. It has to be {CONTRAST}"));
            }
        }
        for (one, two) in &self.apart {
            let (a, b) = (find(one)?, find(two)?);
            if apart(a, b).ok_or_else(|| odd(a, b))? < APART {
                return Err(format!("{one} looks too much like {two}, and they mean different things"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
