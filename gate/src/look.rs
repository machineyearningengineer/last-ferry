//! How Ferry looks, from `brand/look.json`, written out for the site and for the app.
use crate::Any;
use serde::Deserialize;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Deserialize)]
struct Look {
    colour: BTreeMap<String, Colour>,
    /// Words, then what's behind them.
    reads: Vec<(String, String)>,
    words: BTreeMap<String, Words>,
    corner: BTreeMap<String, u32>,
    touch: u32,
    /// What Apple calls it, if it has one. Everywhere else it's `app/assets/icons/NAME.svg`.
    #[serde(default)]
    icons: BTreeMap<String, Option<String>>,
}
#[derive(Deserialize)]
struct Colour {
    light: String,
    dark: String,
    #[serde(rename = "for", default)]
    job: String,
}
#[derive(Deserialize)]
struct Words {
    size: u32,
    line: f64,
    weight: u32,
    #[serde(rename = "for", default)]
    job: String,
}

/// What a phone needs to hit something with a thumb, and what weak eyes need to read it.
const TOUCH: u32 = 44;
const SMALLEST: u32 = 15;
const CONTRAST: f64 = 4.5;

fn read(json: &str) -> Any<Look> {
    let look: Look = serde_json::from_str(json)?;
    if look.touch < TOUCH {
        return Err(format!("brand/look.json: touch is {}. A thumb needs {TOUCH}", look.touch).into());
    }
    if let Some((name, w)) = look.words.iter().find(|(_, w)| w.size < SMALLEST) {
        return Err(format!("brand/look.json: “{name}” is {}. Nothing is smaller than {SMALLEST}", w.size).into());
    }
    for (words, behind) in &look.reads {
        let find = |name: &str| look.colour.get(name).ok_or(format!("brand/look.json: there's no colour “{name}”"));
        let (w, b) = (find(words)?, find(behind)?);
        for (one, two) in [(&w.light, &b.light), (&w.dark, &b.dark)] {
            let c = contrast(one, two).ok_or(format!("brand/look.json: {one} or {two} isn't like #0e1b1e"))?;
            if c < CONTRAST {
                let said = format!("brand/look.json: {words} on {behind} is {c:.1} to 1. It has to be {CONTRAST}");
                return Err(said.into());
            }
        }
    }
    Ok(look)
}
/// How far apart two colours are, as WCAG 2.2 counts it.
fn contrast(one: &str, two: &str) -> Option<f64> {
    let light = |hex: &str| {
        let n = u32::from_str_radix(hex.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
        let part = |shift: u32, much: f64| {
            let c = f64::from(n >> shift & 255) / 255.0;
            much * if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        Some(part(16, 0.2126) + part(8, 0.7152) + part(0, 0.0722))
    };
    let (a, b) = (light(one)?, light(two)?);
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

/// The site's half: names for a stylesheet to use.
pub(crate) fn css(json: &str) -> Any<String> {
    let look = read(json)?;
    let list = |pick: fn(&Colour) -> &str, all: bool| {
        let some = look.colour.iter().filter(|(_, c)| all || c.light != c.dark);
        some.map(|(name, c)| format!("--{name}:{}", pick(c))).collect::<Vec<_>>().join(";")
    };
    let corners = look.corner.iter().map(|(n, px)| format!("--corner-{n}:{px}px")).collect::<Vec<_>>().join(";");
    Ok(format!(
        "/* Made from brand/look.json by `cargo gate make`. Don't edit it here. */\n:root{{color-scheme:light dark;{};{corners};--touch:{}px}}\n@media(prefers-color-scheme:dark){{:root{{{}}}}}\n",
        list(|c| &c.light, true),
        look.touch,
        list(|c| &c.dark, false)
    ))
}
/// The app's colours and icons.
pub(crate) fn forma(json: &str) -> Any<String> {
    let look = read(json)?;
    let mut out =
        "// Made from brand/look.json by `cargo gate make`. Don't edit it here.\nforma ferry\n\ntheme\n".to_string();
    let ink = look.colour.get("ink").ok_or("brand/look.json: there's no ink")?;
    let lamp = look.colour.get("lamp").ok_or("brand/look.json: there's no lamp")?;
    writeln!(out, "  AccentColor = light-dark({}, {})", ink.light, lamp.dark)?;
    for (name, c) in &look.colour {
        if c.light == c.dark {
            writeln!(out, "  {name} = {}  scheme=fixed", c.light)?;
        } else {
            writeln!(out, "  {name} = light-dark({}, {})", c.light, c.dark)?;
        }
    }
    writeln!(out, "\nicons")?;
    for (name, apple) in &look.icons {
        let apple = apple.as_ref().map(|a| format!("sf \"{a}\", ")).unwrap_or_default();
        writeln!(out, "  icon.{name} = icon({apple}svg \"icons/{name}.svg\")")?;
    }
    Ok(out)
}
/// The app's lettering and shapes, as styles to put on things.
pub(crate) fn styles(json: &str) -> Any<String> {
    let look = read(json)?;
    let mut out = "// Made from brand/look.json by `cargo gate make`. Don't edit it here.\n".to_string();
    let big = |name: &str| name[..1].to_uppercase() + &name[1..];
    for (name, w) in &look.words {
        let size = f64::from(w.size) / 16.0;
        // In rems, so it grows with the size of text somebody chose for their whole phone.
        writeln!(
            out,
            "style {}\n  font-size=\"{size}rem\" line-height={} font-weight={}\n",
            big(name),
            w.line,
            w.weight
        )?;
    }
    for (name, px) in &look.corner {
        writeln!(out, "style {}Corner\n  border-radius={px}\n", big(name))?;
    }
    writeln!(out, "style Touch\n  min-height={0} min-width={0}", look.touch)?;
    Ok(out)
}

/// The tables in `DESIGN.md`. The words around them are written by hand, and these can't fall behind.
pub(crate) fn design(json: &str, parts: &[String], page: &str) -> Any<String> {
    let look = read(json)?;
    let mut colours = "| Colour | Day | Night | For |\n|---|---|---|---|\n".to_string();
    for (name, c) in &look.colour {
        writeln!(colours, "| `{name}` | `{}` | `{}` | {} |", c.light, c.dark, c.job)?;
    }
    let mut sizes: Vec<_> = look.words.iter().collect();
    sizes.sort_by_key(|(_, w)| std::cmp::Reverse((w.size, w.weight)));
    let mut lettering = "| Name | Size | Weight | For |\n|---|---|---|---|\n".to_string();
    for (name, w) in sizes {
        writeln!(lettering, "| `{name}` | {} | {} | {} |", w.size, w.weight, w.job)?;
    }
    let mut table = "| Part | When |\n|---|---|\n".to_string();
    for (name, when) in parts.iter().flat_map(|p| described(p)) {
        if when.is_empty() {
            return Err(format!("app/look: say when to use “{name}”, in a comment above it").into());
        }
        writeln!(table, "| `{name}` | {when} |")?;
    }
    let page = fill(page, "lettering", &lettering)?;
    fill(&fill(&page, "colours", &colours)?, "parts", &table)
}
/// Every part in a file, with the comment above it.
fn described(text: &str) -> Vec<(String, String)> {
    let (mut said, mut all) = (vec![], vec![]);
    for line in text.lines() {
        if let Some(words) = line.strip_prefix("// ") {
            said.push(words);
        } else if let Some(name) = line.strip_prefix("component ") {
            all.push((name.trim_end_matches(':').to_string(), std::mem::take(&mut said).join(" ")));
        } else {
            said.clear();
        }
    }
    all
}
fn fill(page: &str, name: &str, table: &str) -> Any<String> {
    let start = format!("<!-- made: {name} -->\n");
    let gone = || format!("DESIGN.md has no place for its {name} table");
    let (before, rest) = page.split_once(&start).ok_or_else(gone)?;
    let (_, after) = rest.split_once("<!-- end -->").ok_or_else(gone)?;
    Ok(format!("{before}{start}{table}<!-- end -->{after}"))
}

/// A screen is put together from the parts and never picks a colour or a size of its own. That's what keeps them alike.
pub(crate) fn strays(path: &str, text: &str) -> Vec<String> {
    let home = path.starts_with("app/look/");
    let stray = |line: &str| {
        let hex =
            line.split('"').any(|s| s.starts_with('#') && s.len() > 3 && s[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        let borrowed = ["-label\"", "glass\"", "-background\"", "AccentColor"].iter().find(|b| line.contains(**b));
        let borrowed = borrowed.filter(|_| !line.contains("-exact-grouped-background"));
        match (hex, borrowed, !home && line.contains("font-size=")) {
            (true, ..) => Some("picks its own colour"),
            (_, Some(_), _) => Some("borrows a look from one kind of device"),
            (.., true) => Some("picks its own size of lettering"),
            _ => None,
        }
    };
    let code = text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//"));
    code.filter_map(|(n, l)| Some((n + 1, stray(l)?)))
        .map(|(n, why)| format!("{path}:{n} {why}. Use brand/look.json and app/look/"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_you_cannot_read_are_refused() {
        assert_eq!(contrast("#000000", "#ffffff").map(f64::round), Some(21.0));
        let with = |sub: &str| {
            format!(
                r##"{{"colour":{{"ink":{{"light":"{sub}","dark":"#ffffff"}},"lamp":{{"light":"#ffffff","dark":"#000000"}}}},
                "reads":[["ink","lamp"]],"words":{{}},"corner":{{}},"touch":48}}"##
            )
        };
        assert!(css(&with("#111111")).is_ok());
        assert!(css(&with("#aaaaaa")).is_err_and(|e| e.to_string().contains("ink on lamp")));
    }

    #[test]
    fn a_part_says_when_to_use_it() {
        let look = r##"{"colour":{},"reads":[],"words":{},"corner":{},"touch":48}"##;
        let page =
            ["lettering", "colours", "parts"].map(|t| format!("<!-- made: {t} -->\nold\n<!-- end -->\n")).concat();
        let made = |part: &str| design(look, &[part.into()], &page);
        let good = made("// One a\n// screen.\ncomponent Go:\n").unwrap_or_default();
        assert!(good.contains("| `Go` | One a screen. |") && !good.contains("old"));
        assert_eq!(design(look, &["// One a\n// screen.\ncomponent Go:\n".into()], &good).ok(), Some(good));
        assert!(made("component Go:\n").is_err_and(|e| e.to_string().contains("Go")));
    }

    #[test]
    fn a_screen_that_goes_its_own_way_is_noticed() {
        let count = |line: &str| strays("app/screens/a.contract", line).len();
        assert_eq!(count("text(\"Hi\", class=Small, color=\"ink\")\n// was #ffffff"), 0);
        for bad in ["color=\"#ffc845\"", "color=\"-exact-label\"", "buttonStyle=\"glass\"", "font-size=13"] {
            assert_eq!(count(bad), 1, "{bad}");
        }
    }
}
