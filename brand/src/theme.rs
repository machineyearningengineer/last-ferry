//! A theme somebody made: a few colours, and maybe corners and lettering. It's plain data, so opening one is harmless.
use crate::{
    CONTRAST, Look, Side,
    colour::{contrast, light, mix},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write};

/// The ones Ferry comes with, besides its own look. They're ordinary theme files.
const BUILT_IN: [&str; 5] = [
    include_str!("../themes/paper.json"),
    include_str!("../themes/kelp.json"),
    include_str!("../themes/dusk.json"),
    include_str!("../themes/coral.json"),
    include_str!("../themes/ink.json"),
];
const OURS: &str = "Ferry";
/// A theme is a few hundred bytes. Anything longer is something else.
const LONGEST: usize = 8192;
const LONGEST_NAME: usize = 40;
/// A cover may be round at its corners, but never so round that it hides the picture.
const ROUNDEST: u32 = 28;
const PILL: u32 = 99;

/// Which letters to use. They're ones we carry or ones already on the device, so a theme never fetches anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lettering {
    /// Commissioner, which Ferry carries.
    #[default]
    Ferry,
    /// Whatever the device uses for everything else.
    Device,
    /// The device's own letters with feet, like a printed book.
    Serif,
}
/// A theme file. Everything but its name can be left out.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// What it's called.
    pub name: String,
    /// Colours by day. `bg`, `ink` and `lamp` are enough, and the rest follow.
    #[serde(default, skip_serializing_if = "Side::is_empty")]
    pub light: Side,
    /// Colours by night.
    #[serde(default, skip_serializing_if = "Side::is_empty")]
    pub dark: Side,
    /// How round things are: `cover`, `card` and `pill`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub corner: BTreeMap<String, u32>,
    /// Which letters to use.
    #[serde(default)]
    pub lettering: Lettering,
}
/// A theme with everything worked out and checked, ready to draw with.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Worn {
    /// What it's called. Somebody else may have written it, so treat it as data.
    pub name: String,
    /// Every colour by day.
    pub light: Side,
    /// Every colour by night.
    pub dark: Side,
    /// Every corner.
    pub corner: BTreeMap<String, u32>,
    /// Which letters to use.
    pub lettering: Lettering,
}

impl Theme {
    /// Reads a theme file. It isn't checked until it's worn.
    pub fn read(json: &str) -> Result<Theme, String> {
        if json.len() > LONGEST {
            return Err("That's too long to be a theme".into());
        }
        let theme: Theme = serde_json::from_str(json).map_err(|e| format!("That isn't a theme: {e}"))?;
        let name = theme.name.trim();
        if name.is_empty() || name.chars().count() > LONGEST_NAME || name.chars().any(char::is_control) {
            return Err(format!("A theme needs a name of up to {LONGEST_NAME} letters"));
        }
        Ok(Theme { name: name.into(), ..theme })
    }
    /// Every theme Ferry comes with. Its own look is first.
    pub fn built_in() -> Result<Vec<Theme>, String> {
        let ours = Theme {
            name: OURS.into(),
            light: Side::new(),
            dark: Side::new(),
            corner: BTreeMap::new(),
            lettering: Lettering::Ferry,
        };
        std::iter::once(Ok(ours)).chain(BUILT_IN.iter().map(|t| Theme::read(t))).collect()
    }
    /// Works out every colour it left out, then checks them all.
    pub fn wear(&self, look: &Look) -> Result<Worn, String> {
        let dark = self.side(look, true, None)?;
        let light = self.side(look, false, Some(&dark))?;
        let mut corner = look.corner.clone();
        for (name, &px) in &self.corner {
            let most = if name == "pill" { PILL } else { ROUNDEST };
            match corner.get_mut(name) {
                None => return Err(format!("There's no corner called “{name}”. Use {}", names(&look.corner))),
                Some(_) if px > most => return Err(format!("{name} is {px} round. The most is {most}")),
                Some(old) => *old = px,
            }
        }
        Ok(Worn { name: self.name.clone(), light, dark, corner, lettering: self.lettering })
    }
    fn side(&self, look: &Look, dark: bool, night: Option<&Side>) -> Result<Side, String> {
        let (mine, when) = if dark { (&self.dark, "dark") } else { (&self.light, "light") };
        let wrong = |why: String| format!("{}, {when}: {why}", self.name);
        if let Some(odd) = mine.keys().find(|name| !look.colour.contains_key(*name)) {
            return Err(wrong(format!("there's no colour called “{odd}”. Use {}", names(&look.colour))));
        }
        if let Some((name, odd)) = mine.iter().find(|(_, hex)| light(hex).is_none()) {
            return Err(wrong(format!("{name} is “{odd}”. Write it like #0e1b1e")));
        }
        let all = fill(mine, &look.side(dark), dark, night).ok_or_else(|| wrong("a colour is missing".into()))?;
        // The device picks a side by the time of day, and its own clock and buttons follow. So each has to be what it says.
        let shade = |name| all.get(name).and_then(|hex| light(hex)).unwrap_or(0.0);
        if (shade("bg") < shade("ink")) != dark {
            let should = if dark { "light words on a dark page" } else { "dark words on a light page" };
            return Err(wrong(format!("it needs {should}")));
        }
        look.fair(&all).map_err(wrong)?;
        Ok(all)
    }
}
fn names<T>(all: &BTreeMap<String, T>) -> String {
    all.keys().map(String::as_str).collect::<Vec<_>>().join(", ")
}

/// Works out the colours a side left out from the ones it has. `ours` is Ferry's, and `night` is the same theme's dark
/// side, once that's done.
fn fill(mine: &Side, ours: &Side, dark: bool, night: Option<&Side>) -> Option<Side> {
    let mine: Side = mine.iter().map(|(name, hex)| (name.clone(), hex.to_lowercase())).collect();
    let mut all = ours.clone();
    all.extend(mine.clone());
    let (bg, ink, lamp) = (all.get("bg")?.clone(), all.get("ink")?.clone(), all.get("lamp")?.clone());
    let reads = |words: &str, behind: &[&str]| behind.iter().all(|b| contrast(words, b).is_some_and(|c| c >= CONTRAST));
    // Starts from a colour, and moves towards the words until it can be read.
    let nearest = |from: &str, behind: &[&str]| {
        (0..=20).filter_map(|n| mix(from, &ink, f64::from(n) / 20.0)).find(|c| reads(c, behind)).unwrap_or(ink.clone())
    };
    let mut set = |name: &str, hex: &str| {
        mine.get(name).cloned().unwrap_or_else(|| {
            all.insert(name.into(), hex.into());
            hex.into()
        })
    };
    // Words on the lamp are whichever can be read. One of black and white always can.
    set("on", [&ink, &bg, "#000000", "#ffffff"].into_iter().find(|c| reads(c, &[&lamp]))?);
    if (Some(&bg), Some(&ink)) != (ours.get("bg"), ours.get("ink")) {
        let lifted = if dark { mix(&bg, &ink, 0.05)? } else { mix(&bg, "#ffffff", 0.6)? };
        let panel = set("panel", &if lifted == bg { mix(&bg, &ink, 0.04)? } else { lifted });
        let sub = set("sub", &nearest(&mix(&ink, &bg, 0.3)?, &[&bg, &panel]));
        set("alarm", &nearest(ours.get("alarm")?, &[&bg, &panel]));
        set("rule", &mix(&bg, &ink, 0.18)?);
        if dark {
            set("night", &bg);
            set("pale", &ink);
            set("mist", &sub);
        }
    }
    // Controls that float over somebody's pictures are the same at any time of day.
    for name in ["night", "pale", "mist"] {
        if let Some(hex) = night.and_then(|n| n.get(name)) {
            set(name, hex);
        }
    }
    Some(all)
}

impl Worn {
    /// The same thing for a web page: a name for each colour and corner.
    pub fn css(&self) -> String {
        let list = |side: &Side, same: Option<&Side>| {
            let some = side.iter().filter(|(name, hex)| same.and_then(|s| s.get(*name)) != Some(hex));
            some.map(|(name, hex)| format!("--{name}:{hex}")).collect::<Vec<_>>().join(";")
        };
        let mut out = format!(":root{{color-scheme:light dark;{}", list(&self.light, None));
        for (name, px) in &self.corner {
            let _ = write!(out, ";--corner-{name}:{px}px");
        }
        let _ =
            write!(out, "}}\n@media(prefers-color-scheme:dark){{:root{{{}}}}}\n", list(&self.dark, Some(&self.light)));
        out
    }
}
