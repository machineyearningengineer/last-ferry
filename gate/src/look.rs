//! How Ferry looks, from `brand/look.json`, written out for the site and for the app.
use crate::Any;
use ferry_look::{Look, Theme};
use std::fmt::Write;

fn read(json: &str) -> Any<Look> {
    Ok(Look::read(json).map_err(|why| format!("brand/look.json: {why}"))?)
}

/// The site's half: names for a stylesheet to use.
pub(crate) fn css(json: &str) -> Any<String> {
    let look = read(json)?;
    let ours = Theme::built_in()?.remove(0).wear(&look)?;
    Ok(format!(
        "/* Made from brand/look.json by `cargo gate make`. Don't edit it here. */\n{}:root{{--touch:{}px}}\n",
        ours.css(),
        look.touch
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
    // Made by us, and the one place that turns a theme into colours.
    if path == "app/look/style.contract" {
        return vec![];
    }
    let home = path.starts_with("app/look/");
    let names: Vec<String> = Look::ours().map(|l| l.colour.into_keys().collect()).unwrap_or_default();
    let stray = |line: &str| {
        let hex =
            line.split('"').any(|s| s.starts_with('#') && s.len() > 3 && s[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        let borrowed = ["-label\"", "glass\"", "-background\"", "AccentColor"].iter().find(|b| line.contains(**b));
        let borrowed = borrowed.filter(|_| !line.contains("-exact-grouped-background"));
        // `"ink"` or `"2px solid ink"`, where `look.ink` would follow the theme.
        let paints = |s: &str| s == s.trim() && (!s.contains(' ') || s.starts_with(|c: char| c.is_ascii_digit()));
        let last = |s: &str| names.iter().any(|n| s.split(' ').next_back() == Some(n));
        let fixed = line.split('"').skip(1).step_by(2).any(|s| paints(s) && last(s));
        match (hex, borrowed, !home && line.contains("font-size=")) {
            (true, ..) => Some("picks its own colour"),
            _ if fixed => Some("names a colour a theme can't reach. Write `look.ink`, not \"ink\""),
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
        assert_eq!(count("text(\"Hi\", class=Small, color=look.ink)\n// was #ffffff"), 0);
        for bad in [
            "color=\"ink\"",
            "border=\"2px solid ink\"",
            "color=\"#ffc845\"",
            "color=\"-exact-label\"",
            "buttonStyle=\"glass\"",
            "font-size=13",
        ] {
            assert_eq!(count(bad), 1, "{bad}");
        }
    }
}
