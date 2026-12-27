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
    let code: Vec<_> = text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")).collect();
    let mut wrong: Vec<_> = code
        .iter()
        .filter_map(|(n, l)| Some((n, stray(l).or_else(|| off_scale(&look, l))?)))
        .map(|(n, why)| format!("{path}:{} {why}. Use brand/look.json and app/look/", n + 1))
        .collect();
    let unsaid = code.iter().filter_map(|(n, l)| Some((n, misspoken(l, never)?)));
    wrong.extend(unsaid.map(|(n, why)| format!("{path}:{} {why}. See docs/words.md", n + 1)));
    wrong
}

/// A gap, a corner or a time that isn't one of ours. A sum in `${…}` is worked out, not picked, so it's left alone.
fn off_scale(look: &Look, line: &str) -> Option<&'static str> {
    let room = ["gap", "row-gap", "column-gap"].iter().any(|name| given(line, name).any(|v| !on(&v, &look.room)));
    let sides = ["", "-top", "-right", "-bottom", "-left"];
    let around =
        |s: &&str| ["padding", "margin"].iter().any(|n| given(line, &format!("{n}{s}")).any(|v| !on(&v, &look.room)));
    if room || sides.iter().any(around) {
        return Some("picks its own gap");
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
    let timed = given(line, "transition").any(|v| {
        v.split([' ', ',', '"', '`'])
            .filter(|t| t.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
            .any(|t| !duration(t).is_some_and(|ms| look.pace.contains_key(&ms)))
    });
    timed.then_some("picks its own time to move")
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
        ] {
            assert_eq!(count(bad), 1, "{bad}");
        }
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
            r#"text(a, transition="opacity 0.5s ease")"#,
            r#"text(a, transition="opacity .300s ease 0.09s")"#,
            r#"text(a, transition="opacity 300ms ease")"#,
            "text(a, transition=\"opacity 700ms ease 1s\")",
        ] {
            assert_eq!(count(good), 0, "{good}");
        }
        for bad in [
            "row(gap=10)",
            "button(min-height=44)",
            "row(gap=(wide ? 24 : 15))",
            "row(padding=\"0 18px\")",
            "row(padding=`8px ${edge}px 28px`)",
            "row(margin-top=7)",
            "row(padding=\"calc(9px + var(--safe-top)) 8px\")",
            "row(margin-top=-9)",
            "row(border-radius=24)",
            "row(border-radius=99)",
            r#"text(a, transition="opacity .301s ease")"#,
            r#"text(a, transition="opacity .30001s ease")"#,
            r#"text(a, transition="opacity 301ms ease")"#,
            "text(a, transition=\"opacity 2s ease\")",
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
