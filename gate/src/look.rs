//! How Ferry looks, from `brand/look.json`, written out for the site and for the app.
use crate::{Any, title};
use ferry_look::{Look, Theme};
use std::fmt::Write;

fn read(json: &str) -> Any<Look> {
    Ok(Look::read(json).map_err(|why| format!("brand/look.json: {why}"))?)
}

/// The site's half: names for a stylesheet to use.
pub(crate) fn css(json: &str) -> Any<String> {
    let look = read(json)?;
    let ours = Theme::built_in()?.remove(0).wear(&look)?;
    let mut rest = format!("--touch:{}px", look.touch);
    for (name, c) in &look.scene {
        write!(rest, ";--paint-{name}:{}", c.dark)?;
    }
    for (name, m) in &look.moves {
        write!(rest, ";--move-{name}:{}", m.css())?;
    }
    Ok(format!(
        "/* Made from brand/look.json by `cargo gate make`. Don't edit it here. */\n{}:root{{{rest}}}\n",
        ours.css()
    ))
}
/// Every theme Ferry comes with, worked out, for the site to try on.
pub(crate) fn themes(json: &str) -> Any<String> {
    let look = read(json)?;
    let all = Theme::built_in()?.iter().map(|t| t.wear(&look)).collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::to_string_pretty(&all)? + "\n")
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
/// Our own drawings, as shapes. A Mac can't find a picture of ours by its name, and can draw a shape.
pub(crate) fn drawings(json: &str, svg: impl Fn(&str) -> std::io::Result<String>) -> Any<String> {
    let look = read(json)?;
    let mut out = "// Made from brand/look.json and app/assets/icons by `cargo gate make`. Don't edit it here.\nfn drawing(name: string) -> string = match name { ".to_string();
    for name in look.icons.iter().filter(|(_, apple)| apple.is_none()).map(|(name, _)| name) {
        let svg = svg(&format!("app/assets/icons/{name}.svg"))?;
        let shapes: Vec<_> = svg.split("<path d=\"").skip(1).filter_map(|s| s.split('"').next()).collect();
        if shapes.is_empty() {
            return Err(format!("app/assets/icons/{name}.svg has no shapes").into());
        }
        write!(out, "case \"icon.{name}\" => \"{}\", ", shapes.join(" "))?;
    }
    writeln!(out, "case _ => \"\" }}")?;
    Ok(out)
}
/// The app's lettering and shapes, as styles to put on things.
pub(crate) fn styles(json: &str) -> Any<String> {
    let look = read(json)?;
    let mut out = "// Made from brand/look.json by `cargo gate make`. Don't edit it here.\n".to_string();
    for (name, w) in &look.words {
        let size = f64::from(w.size) / 16.0;
        // In rems, so it grows with the size of text somebody chose for their whole phone.
        writeln!(
            out,
            "style {}\n  font-size=\"{size}rem\" line-height={} font-weight={}\n",
            title(name),
            w.line,
            w.weight
        )?;
    }
    // An iPhone hangs a menu only on a button of its own, and one of those sets its own line height.
    if let Some(small) = look.words.get("small") {
        writeln!(out, "style Face\n  font-size=\"{}rem\"\n", f64::from(small.size) / 16.0)?;
    }
    writeln!(out, "style Touch\n  min-height={0} min-width={0}\n", look.touch)?;
    // A theme arrives as one list of words, so it can be kept and be there before the first thing is drawn. Until
    // somebody picks one, each colour is the name of its own, from app.forma.
    let colours = look.colour.keys().map(|name| (name.clone(), name.clone()));
    let corners = look.corner.iter().map(|(name, px)| (format!("{name}_corner"), format!("{px}px")));
    let rest = [("font", "Ferry Words"), ("tint", "AccentColor")].map(|(a, b)| (a.to_string(), b.to_string()));
    let all: Vec<_> = colours.chain(corners).chain(rest).collect();
    writeln!(
        out,
        "// What a theme can change. Screens say `look.ink`, never `ink`, or a theme couldn't reach them.\ntype Look = {{"
    )?;
    all.iter().try_for_each(|(name, _)| writeln!(out, "  {name}: string,"))?;
    writeln!(out, "}}\nfn wear(all: string[{}]) -> Look = Look(", all.len())?;
    for (n, (name, plain)) in all.iter().enumerate() {
        writeln!(out, "  {name}=(all.at({n}) ?? \"{plain}\"),")?;
    }
    writeln!(out, ")")?;
    Ok(out)
}

/// Everything native code may use: how it moves, what it's painted with and how round it is.
pub(crate) fn native(json: &str) -> Any<String> {
    let look = read(json)?;
    let mut out = include_str!("native.swift").to_string();
    let mut moves = String::new();
    for (name, m) in &look.moves {
        let [a, b, c, d] = m.curve;
        let time = f64::from(m.time) / 1000.0;
        writeln!(moves, "  /// {}. {}.", m.says, m.job)?;
        writeln!(moves, "  static let {name} = Move(time: {time}, a: {a}, b: {b}, c: {c}, d: {d})")?;
    }
    let mut shades = String::new();
    for (name, c) in look.colour.iter().chain(&look.scene) {
        let hex = |s: &str| s.trim_start_matches('#').to_uppercase();
        writeln!(shades, "  /// {}.", c.job)?;
        writeln!(shades, "  static let {name} = Shade(light: 0x{}, dark: 0x{})", hex(&c.light), hex(&c.dark))?;
    }
    let mut corners = String::new();
    for (name, px) in &look.corner {
        writeln!(corners, "  static let {name}: CGFloat = {px}")?;
    }
    for (mark, made) in [("  // MOVES\n", moves), ("  // SHADES\n", shades), ("  // CORNERS\n", corners)] {
        out = out.replace(mark, &made);
    }
    Ok(out)
}

/// The tables in `DESIGN.md`. The words around them are written by hand, and these can't fall behind.
pub(crate) fn design(json: &str, parts: &[String], page: &str) -> Any<String> {
    let look = read(json)?;
    let mut colours = "| Colour | Day | Night | For |\n|---|---|---|---|\n".to_string();
    for (name, c) in &look.colour {
        writeln!(colours, "| `{name}` | `{}` | `{}` | {} |", c.light, c.dark, c.job)?;
    }
    let mut scene = "| Paint | Day | Night | For |\n|---|---|---|---|\n".to_string();
    for (name, c) in &look.scene {
        if look.colour.contains_key(name) {
            return Err(format!("brand/look.json: “{name}” is a colour and a paint. One name means one thing").into());
        }
        writeln!(scene, "| `{name}` | `{}` | `{}` | {} |", c.light, c.dark, c.job)?;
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
    let page = &fill(page, "scene", &scene)?;
    let page = fill(page, "lettering", &lettering)?;
    let steps = |head: &str, all: &std::collections::BTreeMap<u32, String>| {
        all.iter().fold(format!("| {head} | For |\n|---|---|\n"), |t, (n, job)| t + &format!("| {n} | {job} |\n"))
    };
    let page = fill(&page, "room", &steps("Points", &look.room))?;
    let page = fill(&page, "pace", &steps("Thousandths of a second", &look.pace))?;
    let mut moves = "| Move | It says | Milliseconds | Curve | How it goes |\n|---|---|---:|---|---|\n".to_string();
    for (name, m) in &look.moves {
        writeln!(moves, "| `{name}` | {} | {} | `{}` | {} |", m.says, m.time, m.css(), m.job)?;
    }
    let page = fill(&page, "moves", &moves)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_says_when_to_use_it() {
        let look = r##"{"colour":{},"reads":[],"words":{},"corner":{},"touch":48}"##;
        let page = ["lettering", "colours", "parts", "room", "pace", "moves", "scene"]
            .map(|t| format!("<!-- made: {t} -->\nold\n<!-- end -->\n"))
            .concat();
        let made = |part: &str| design(look, &[part.into()], &page);
        let good = made("// One a\n// screen.\ncomponent Go:\n").unwrap_or_default();
        assert!(good.contains("| `Go` | One a screen. |") && !good.contains("old"));
        assert_eq!(design(look, &["// One a\n// screen.\ncomponent Go:\n".into()], &good).ok(), Some(good));
        assert!(made("component Go:\n").is_err_and(|e| e.to_string().contains("Go")));
    }
}
