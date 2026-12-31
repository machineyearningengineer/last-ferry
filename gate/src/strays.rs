//! What a screen may not decide for itself: a colour, a size, a gap, a corner, how long it moves, or a word we don't say.
use ferry_look::Look;

/// A screen is put together from the parts and never picks a colour or a size of its own. That's what keeps them alike.
pub(crate) fn strays(path: &str, text: &str, never: &[String]) -> Vec<String> {
    // Made by us, and the one place that turns a theme into colours.
    if path == "app/look/style.contract" {
        return vec![];
    }
    let home = path.starts_with("app/look/");
    let Ok(look) = Look::ours() else { return vec!["brand/look.json can't be read".into()] };
    let names: Vec<String> = look.colour.keys().cloned().collect();
    let stray = |line: &str| {
        let hex =
            line.split('"').any(|s| s.starts_with('#') && s.len() > 3 && s[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        let borrowed = ["-label\"", "glass\"", "-background\"", "AccentColor"]
            .iter()
            .find(|b| line.replace("magnifyingglass", "").contains(**b));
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
    let code: Vec<_> = text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")).collect();
    let mut wrong: Vec<_> = code
        .iter()
        .filter_map(|(n, l)| Some((n, stray(l).or_else(|| off_scale(&look, l, home))?)))
        .map(|(n, why)| format!("{path}:{} {why}. Use brand/look.json and app/look/", n + 1))
        .collect();
    let unsaid = code.iter().filter_map(|(n, l)| Some((n, misspoken(l, never)?)));
    wrong.extend(unsaid.map(|(n, why)| format!("{path}:{} {why}. See docs/words.md", n + 1)));
    wrong
}

/// The same for what's drawn natively. Swift takes its colours, curves, times and corners from `Ours.swift`, which is made
/// from the same file as a screen's. Black, white, 0 and anything worked out from something else are fine.
pub(crate) fn native(path: &str, text: &str) -> Vec<String> {
    if path.ends_with("/Ours.swift") {
        return vec![];
    }
    let code = text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//"));
    code.filter_map(|(n, l)| Some((n, own(l)?)))
        .map(|(n, why)| format!("{path}:{} {why}. Use brand/look.json and Ours.swift", n + 1))
        .collect()
}
/// What a line of Swift, or of a shader inside it, decided for itself.
fn own(line: &str) -> Option<&'static str> {
    let number = |s: &str| s.trim().parse::<f64>().ok();
    let picked = |s: &str| number(s).is_some_and(|n| n != 0.0 && n != 1.0);
    let after = |mark: &'static str| line.match_indices(mark).map(move |(at, _)| &line[at + mark.len()..]);
    let parts = |rest: &str| inside(rest).split(',').map(|p| p.trim().to_string()).collect::<Vec<_>>();
    let mixed = after("Color(").any(|rest| {
        // `gray: dark ? 0.12 : 0.9` is two colours picked in one place.
        parts(rest).iter().filter(|p| !p.starts_with("alpha:")).any(|p| p.split([':', '?', ' ']).any(picked))
    });
    let triple =
        ["float3(", "SIMD3(", "SIMD4(", "SIMD4<Float>(", "SIMD3<Float>("].into_iter().flat_map(after).any(|rest| {
            let first: Vec<_> = parts(rest).into_iter().take(3).collect();
            let shade = |p: &String| number(p).is_some_and(|n| (0.0..=1.0).contains(&n));
            first.len() == 3 && first.iter().all(shade) && first.iter().any(|p| picked(p))
        });
    let hex =
        after("\"#").any(|s| s.len() > 6 && s.is_char_boundary(6) && s[..6].bytes().all(|b| b.is_ascii_hexdigit()));
    if mixed || triple || hex {
        return Some("picks its own colour");
    }
    if ["AccentColor", "Color.system", ".labelColor", "Color.label"].iter().any(|b| line.contains(b)) {
        return Some("borrows a colour from one kind of device");
    }
    if ["CAMediaTimingFunction(", "easeIn", "easeOut", ".spring", "Spring"].iter().any(|c| line.contains(c)) {
        return Some("moves in a way that isn't one of ours");
    }
    // `duration: 0.3`, `duration = 0.3` and `(how.duration, how.curve) = (0.3, …)`.
    let starts = |rest: &str| rest.trim_start_matches([' ', ':', '=', '(']).starts_with(|c: char| c.is_ascii_digit());
    let listed = |rest: &str| rest.starts_with([',', ')']) && rest.split_once("= (").is_some_and(|(_, v)| starts(v));
    if after("uration").any(|r| (r.starts_with([':', ' ', '=']) && starts(r)) || listed(r)) {
        return Some("picks its own time to move");
    }
    let round = after("cornerRadius")
        .any(|r| r.starts_with(" = ") && r[3..].starts_with(|c: char| c.is_ascii_digit() && c != '0'));
    round.then_some("picks its own corner")
}
/// What's between a bracket that's just been opened and the one that closes it.
fn inside(rest: &str) -> &str {
    let mut deep = 0;
    let end = rest.find(|c| {
        deep += i32::from(c == '(') - i32::from(c == ')');
        deep < 0
    });
    &rest[..end.unwrap_or(rest.len())]
}

/// The same for the site. It may paint a picture of its own, so only a colour that's already ours is refused there: it has a
/// name, and a copy would be left behind. Every movement takes one of our curves, and something that never stops is `linear`.
pub(crate) fn site(path: &str, text: &str) -> Vec<String> {
    if path == "site/look.css" {
        return vec![];
    }
    let Ok(look) = Look::ours() else { return vec!["brand/look.json can't be read".into()] };
    let curves: Vec<_> = look.moves.values().map(ferry_look::Move::css).collect();
    let named = look.scene.iter().map(|(n, c)| (format!("paint-{n}"), c));
    let ours: Vec<_> = look.colour.iter().map(|(n, c)| (n.clone(), c)).chain(named).collect();
    let sheet = path.ends_with(".css");
    let why = |line: &str| {
        let plain = curves.iter().fold(line.to_string(), |l, c| l.replace(c.as_str(), ""));
        let named = [" ease-", ":ease-", "\"ease", "cubic-bezier("].iter().any(|c| plain.contains(c));
        let borrowed = named || sheet && [" ease", ":ease"].iter().any(|c| plain.contains(c));
        let still = |v: &str| ["var(--move-", "none", "linear", "inherit"].iter().any(|w| v.contains(w));
        let moves = ["transition:", "animation:"].iter().flat_map(|m| line.split(m).skip(1));
        let bare = sheet && moves.filter_map(|v| v.split([';', '}']).next()).any(|v| !still(v));
        if borrowed || bare {
            return Some("moves in a way that isn't one of ours. Write `var(--move-dock)` or another".to_string());
        }
        let used = |c: &&(String, &ferry_look::Colour)| c.1.light == c.1.dark && paints(line, &c.1.light);
        let (name, _) = ours.iter().filter(|_| sheet).find(used)?;
        Some(format!("copies a colour that has a name. Write `var(--{name})`"))
    };
    let lines = text.lines().enumerate().filter_map(|(n, l)| Some((n, why(l)?)));
    lines.map(|(n, why)| format!("{path}:{} {why}. See brand/look.json", n + 1)).collect()
}
/// Whether a line says this colour, and not a see-through one that starts the same.
fn paints(line: &str, hex: &str) -> bool {
    let line = line.to_lowercase();
    line.match_indices(hex).any(|(at, _)| !line[at + hex.len()..].starts_with(|c: char| c.is_ascii_hexdigit()))
}

/// A gap, a corner or a time that isn't one of ours. A sum in `${…}` is worked out, not picked, so it's left alone.
fn off_scale(look: &Look, line: &str, home: bool) -> Option<&'static str> {
    let room = ["gap", "row-gap", "column-gap"].iter().any(|name| given(line, name).any(|v| !on(&v, &look.room)));
    let sides = ["", "-top", "-right", "-bottom", "-left"];
    let around =
        |s: &&str| ["padding", "margin"].iter().any(|n| given(line, &format!("{n}{s}")).any(|v| !on(&v, &look.room)));
    if room || sides.iter().any(around) {
        return Some("picks its own gap");
    }
    if ["popover", "showPopover("].iter().any(|word| line.contains(word)) {
        return Some("lets the device draw its menu. There's `Menu`");
    }
    // A page's own bar still holds a search field that belongs to the window.
    let field = line.contains("input(") && !["search", "range"].iter().any(|t| line.contains(&format!("type=\"{t}\"")));
    if field && !line.contains("appearance=\"none\"") {
        return Some("lets the device draw its field. There's `Field`");
    }
    if line.contains("\"dashed\"") {
        return Some("asks for a dashed border, which a Mac paints solid. There's `Stub`");
    }
    if !home && line.contains("class=Entry") {
        return Some("makes a field of its own. There's `Field`, `NameField`, `NumberField` and `Secret`");
    }
    if !home && line.contains("button(") && line.contains("look.pill_corner") && line.contains("background-color=look.")
    {
        return Some("makes a button of its own. There's `Go`, `Plain`, `Pale` and `Pill`");
    }
    let low = given(line, "min-height").any(|v| v.parse().is_ok_and(|n: u32| n > 0 && n < look.touch));
    if low && line.contains("button(") {
        return Some("is too low to press");
    }
    // A dot or a stop is round in every theme. It's the one thing with a width and a height of its own.
    let dot = given(line, "width")
        .next()
        .is_some_and(|w| given(line, "height").next().is_some_and(|h| w == h || line.contains("aria-hidden=true")));
    if given(line, "border-radius")
        .any(|v| v.starts_with(|c: char| c.is_ascii_digit()) && v != "0" && !(v == "99" && dot))
    {
        return Some("picks its own corner, so a theme can't change it");
    }
    // The numbers inside a curve aren't times. Which curve it is comes next.
    let ours: Vec<_> = look.moves.values().map(ferry_look::Move::css).collect();
    let timed = given(line, "transition").any(|v| {
        ours.iter()
            .fold(v, |v, curve| v.replace(curve.as_str(), ""))
            .split([' ', ',', '"', '`'])
            .filter(|t| t.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
            .any(|t| !duration(t).is_some_and(|ms| look.pace.contains_key(&ms)))
    });
    if timed {
        return Some("picks its own time to move");
    }
    let moves = line.contains("transition=") || line.contains("animation=");
    (moves && foreign(line, &ours)).then_some("moves in a way that isn't one of ours, so it doesn't say what happened")
}

/// Whether something that moves takes a curve that has no meaning here.
fn foreign(line: &str, ours: &[String]) -> bool {
    line.split(['"', '`']).skip(1).step_by(2).any(|said| {
        let plain = ours.iter().fold(said.to_string(), |s, curve| s.replace(curve.as_str(), "OURS"));
        let times = plain.split([' ', ',']).filter(|t| duration(t).is_some()).count();
        // A list has a curve for each thing that moves. One with a wait as well has two times.
        let moving = plain.split(',').filter(|part| part.split(' ').any(|t| duration(t).is_some())).count();
        times > 0 && plain.matches("OURS").count() < moving
    })
}

/// Parse decimal CSS times without rounding a fraction of a millisecond onto the scale.
fn duration(token: &str) -> Option<u32> {
    let (number, places) = match token.strip_suffix("ms") {
        Some(ms) => (ms, 0),
        None => (token.strip_suffix('s')?, 3),
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > places || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    format!("{whole}{fraction:0<places$}").parse().ok()
}

/// What a line gives one of its settings, such as `8` for `gap=8`.
fn given(line: &str, name: &str) -> impl Iterator<Item = String> {
    let start = format!("{name}=");
    let own = |at: usize| line[..at].ends_with([' ', '(']);
    let all: Vec<_> =
        line.match_indices(&start).filter(|(at, _)| own(*at)).map(|(at, _)| value(&line[at + start.len()..])).collect();
    all.into_iter()
}
/// Up to the comma or bracket that ends it, whatever is quoted or nested inside.
fn value(rest: &str) -> String {
    let (mut deep, mut quote) = (0, None);
    let ends = rest.char_indices().find(|(_, c)| {
        match (quote, c) {
            (Some(q), c) if *c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '`') => quote = Some(*c),
            (None, '(') => deep += 1,
            (None, ')') if deep > 0 => deep -= 1,
            (None, ',' | ')') => return deep == 0,
            _ => {}
        }
        false
    });
    rest[..ends.map_or(rest.len(), |(at, _)| at)].to_string()
}
/// Every plain number in it is on the scale. 0, a share such as `10%`, a `--name` and anything in `${…}` are fine.
fn on(value: &str, scale: &std::collections::BTreeMap<u32, String>) -> bool {
    let mut plain = String::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once("${") {
        plain += before;
        plain += "x";
        rest = after.split_once('}').map_or("", |(_, after)| after);
    }
    plain += rest;
    let words = plain.split(|c: char| !(c.is_ascii_alphanumeric() || "%.-_".contains(c)));
    words.filter(|w| !w.starts_with("--") && w.starts_with(|c: char| c.is_ascii_digit() || c == '-')).all(|w| {
        w.ends_with('%') || w.trim_end_matches("px").parse().is_ok_and(|n: u32| n == 0 || scale.contains_key(&n))
    })
}

/// The words we don't use, from the last column of the first table in `docs/words.md`.
pub(crate) fn never(words: &str) -> Vec<String> {
    let rows = words.lines().skip_while(|l| !l.contains("| Not this |")).skip(2).take_while(|l| l.starts_with('|'));
    let last = rows.filter_map(|l| l.trim_end_matches('|').rsplit('|').next());
    last.flat_map(|c| c.split(',')).map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect()
}
/// Something on the screen that isn't how we talk.
fn misspoken(line: &str, never: &[String]) -> Option<String> {
    // Only what somebody reads: it starts with a capital or has a space in it. The rest are names in the code.
    let strings = line.split(['"', '`']).skip(1).step_by(2);
    let read = strings.filter(|s| s.contains(' ') || s.starts_with(|c: char| c.is_uppercase()));
    read.into_iter().find_map(|s| {
        let low = s.to_lowercase();
        let words: Vec<_> = low.split(|c: char| !c.is_alphanumeric()).collect();
        let has = |w: &&String| {
            let one: Vec<_> = w.split(' ').collect();
            words.windows(one.len()).any(|x| x == one || x.join(" ").strip_suffix('s') == Some(w.as_str()))
        };
        if let Some(w) = never.iter().find(has) {
            return Some(format!("says “{w}”"));
        }
        let inside = |c: char| {
            s.split(c)
                .collect::<Vec<_>>()
                .windows(2)
                .any(|p| p[0].ends_with(char::is_alphabetic) && p[1].starts_with(char::is_alphabetic))
        };
        if inside('\'') {
            return Some("has a straight ' where a curly ’ goes".into());
        }
        s.contains('·').then(|| "puts a dot between two facts. Use a comma".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(line: &str) -> usize {
        strays(
            "app/screens/a.contract",
            line,
            &never("| Part | Say this | Not this |\n|---|---|---|\n| Ferry | It | Node, peer |\n"),
        )
        .len()
    }

    #[test]
    fn a_screen_that_goes_its_own_way_is_noticed() {
        assert_eq!(count("text(\"Hi\", class=Small, color=look.ink)\n// was #ffffff"), 0);
        for bad in [
            "color=\"ink\"",
            "border=\"2px solid ink\"",
            "color=\"#ffc845\"",
            "color=\"-exact-label\"",
            "buttonStyle=\"glass\"",
            "font-size=13",
            "column(id=\"rate\", popover=\"auto\"):",
            "input(value=name, placeholder=\"Name\")",
            "input(value=name, appearance=\"none\", class=Entry)",
            "column(border-width=2, border-style=\"dashed\", border-color=look.rule)",
        ] {
            assert_eq!(count(bad), 1, "{bad}");
        }
    }

    #[test]
    fn native_code_that_goes_its_own_way_is_noticed() {
        for good in [
            "layer.backgroundColor = Shade.deep.cg()",
            "let paper = CGColor(gray: dark ? 0 : 1, alpha: 1)",
            "CGColor(srgbRed: most.x / most.w, green: g, blue: b, alpha: 1)",
            "(how.duration, how.timingFunction) = (Move.dock.time, Move.dock.curve)",
            "UIView.animate(withDuration: Move.cast.time) {",
            "asked.duration(to: .now) > .seconds(8)",
            "layer.cornerRadius = 0",
            "p = float3(0, 0, 1);",
            "float3 sun = normalize(float3(-.25 * air.way, -.35, 1));",
            "m.lit = SIMD4(lamp.x, lamp.y, 54 * k, 0.62 * warm)",
            "// was #ffc845",
        ] {
            assert_eq!(super::native("a.swift", good).len(), 0, "{good}");
        }
        for bad in [
            "CGColor(srgbRed: 0.024, green: 0.051, blue: 0.059, alpha: 1)",
            "NSColor(white: dark ? 0.6 : 0.4, alpha: 1)",
            "float3 c = mix(float3(.95, .94, .91), blank, 1);",
            "board.tint = SIMD4(0.93, 0.92, 0.89, 1)",
            "let hue = \"#ffc845\"",
            "line.borderColor = NSColor.controlAccentColor.cgColor",
            "slide.duration = 0.28",
            "UIView.animate(withDuration: 0.3) {",
            "($0.duration, $0.timingFunction) = (0.35, Move.cast.curve)",
            "CAMediaTimingFunction(name: .easeOut)",
            "layer.cornerRadius = 12",
        ] {
            assert_eq!(super::native("a.swift", bad).len(), 1, "{bad}");
        }
        assert!(super::native("app/modules/ferry/apple/Ours.swift", "slide.duration = 0.28").is_empty());
    }

    #[test]
    fn the_site_uses_our_colours_and_curves_by_name() {
        for good in [
            "a{color:var(--lamp);transition:color .3s var(--move-dock)}",
            "a{color:#1b2450;box-shadow:0 1px 2px #0e1b1e12;transition:none}",
            "a{animation:drift 2s linear infinite}",
        ] {
            assert_eq!(super::site("site/a.css", good).len(), 0, "{good}");
        }
        for bad in [
            "a{color:#FFC845}",
            "a{transition:color .3s}",
            "a{transition:color .3s ease-out}",
            "a{animation:in 1s cubic-bezier(.1,0,.1,1)}",
        ] {
            assert_eq!(super::site("site/a.css", bad).len(), 1, "{bad}");
        }
        assert_eq!(super::site("site/a.js", "easing: \"cubic-bezier(0.2, 0.7, 0.1, 1)\", fill: \"#ffc845\"").len(), 0);
        assert_eq!(super::site("site/a.js", "easing: \"ease-in\"").len(), 1);
    }

    #[test]
    fn every_gap_corner_and_time_is_on_the_scale() {
        for good in [
            "row(gap=8, padding=\"0 16px\")",
            "row(gap=(wide ? 24 : 16), margin=\"0 auto\")",
            "row(padding=`8px ${edge - 14}px 20%`)",
            "row(padding=\"var(--safe-top) max(16px, var(--safe-right)) 8px\")",
            "row(border-radius=look.pill_corner)",
            "row(width=20, height=20, border-radius=99)",
            r#"text(a, transition="opacity 0.5s cubic-bezier(0.2, 0.7, 0.1, 1)")"#,
            r#"text(a, transition="opacity .300s cubic-bezier(0.2, 0.7, 0.1, 1) 0.09s")"#,
            r#"text(a, transition="opacity 300ms cubic-bezier(0.2, 0.7, 0.1, 1)")"#,
            "text(a, transition=\"opacity 700ms cubic-bezier(0.2, 0.7, 0.1, 1) 1s\")",
        ] {
            assert_eq!(count(good), 0, "{good}");
        }
        for bad in [
            "row(gap=10)",
            r#"text(a, transition="opacity 300ms ease-out")"#,
            r#"text(a, transition="opacity 300ms")"#,
            r#"text(a, animation="showTag 200ms cubic-bezier(0.1, 0, 0.1, 1) both")"#,
            r#"text(a, transition="opacity 240ms cubic-bezier(0.2, 0.7, 0.1, 1), translate 240ms ease")"#,
            "button(min-height=44)",
            "button(press=go, border-radius=look.pill_corner, background-color=look.night)",
            "row(gap=(wide ? 24 : 15))",
            "row(padding=\"0 18px\")",
            "row(padding=`8px ${edge}px 28px`)",
            "row(margin-top=7)",
            "row(padding=\"calc(9px + var(--safe-top)) 8px\")",
            "row(margin-top=-9)",
            "row(border-radius=24)",
            "row(border-radius=99)",
            r#"text(a, transition="opacity .301s cubic-bezier(0.2, 0.7, 0.1, 1)")"#,
            r#"text(a, transition="opacity .30001s cubic-bezier(0.2, 0.7, 0.1, 1)")"#,
            r#"text(a, transition="opacity 301ms cubic-bezier(0.2, 0.7, 0.1, 1)")"#,
            "text(a, transition=\"opacity 2s cubic-bezier(0.2, 0.7, 0.1, 1)\")",
        ] {
            assert_eq!(count(bad), 1, "{bad}");
        }
    }

    #[test]
    fn a_screen_talks_the_way_we_do() {
        for good in ["text(\"Copy from your phone\")", "row(testId=\"peer\")", "text(\"It’s here\")"] {
            assert_eq!(count(good), 0, "{good}");
        }
        for bad in ["text(\"Two peers have it\")", "text(\"It's here\")", "text(\"Moth · English\")"] {
            assert_eq!(count(bad), 1, "{bad}");
        }
    }
}
