//! Everything that can happen to a chapter, in every state it can be in. `spec/grid.json` has a square for each, and this
//! refuses an empty one. So nobody finds out what happens there from a person whose comics are gone.
use crate::Any;
use serde_json::Value;
use std::fmt::Write;

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, field: &str) -> &'a [Value] {
    v[field].as_array().map_or(&[], Vec::as_slice)
}
/// The one square for this event in this state.
fn squares<'a>(event: &'a Value, state: &'a str) -> impl Iterator<Item = &'a Value> {
    list(event, "squares").iter().filter(move |s| list(s, "in").iter().any(|id| id == state))
}

/// Squares that are empty, filled twice, or point at a proof that isn't there.
pub(crate) fn holes(grid: &str, read: impl Fn(&str) -> Option<String>) -> Any<Vec<String>> {
    let grid: Value = serde_json::from_str(grid)?;
    let mut wrong = vec![];
    for event in list(&grid, "events") {
        let when = text(event, "when");
        for state in list(&grid, "states").iter().map(|s| text(s, "id")) {
            match squares(event, state).count() {
                1 => {}
                0 => wrong.push(format!(
                    "Nobody has said what happens to a {state} chapter when: {when}. Fill it in spec/grid.json"
                )),
                n => wrong.push(format!("spec/grid.json says {n} things about a {state} chapter when: {when}")),
            }
        }
        for square in list(event, "squares") {
            let ids = list(square, "in");
            if ids.is_empty() || text(square, "does").trim().is_empty() {
                wrong.push(format!("Empty square in spec/grid.json for {when}"));
            }
            for (i, id) in ids.iter().enumerate() {
                if ids[..i].contains(id) || !list(&grid, "states").iter().any(|s| id == text(s, "id")) {
                    wrong.push(format!("Repeated or unknown state {id} in spec/grid.json for {when}"));
                }
            }
            let (file, name) =
                (square["proof"][0].as_str().unwrap_or_default(), square["proof"][1].as_str().unwrap_or_default());
            if name.is_empty() || !read(file).is_some_and(|all| all.contains(name)) {
                wrong.push(format!(
                    "spec/grid.json says “{name}” in {file} proves “{}”. It isn't there",
                    text(square, "does")
                ));
            }
        }
    }
    Ok(wrong)
}

/// The same thing to read.
pub(crate) fn page(grid: &str) -> Any<String> {
    let grid: Value = serde_json::from_str(grid)?;
    let mut out = String::from(
        "# What happens to a chapter\n\nMade from [`spec/grid.json`](../spec/grid.json) by `cargo gate make`. Every square says what happens and links to \
         what proves it. The build fails if one is empty.\n\nFor any device of yours, a chapter is in one of these states:\n\n| State | How we know |\n|---|---|\n",
    );
    for state in list(&grid, "states") {
        writeln!(out, "| {} | {} |", title(text(state, "id")), text(state, "is"))?;
    }
    for event in list(&grid, "events") {
        write!(out, "\n## {}\n\n| If it’s | Then |\n|---|---|\n", text(event, "when"))?;
        for square in list(event, "squares") {
            let states: Vec<&str> = list(square, "in").iter().filter_map(Value::as_str).collect();
            let states =
                if states.len() == list(&grid, "states").len() { "anything".into() } else { states.join(", ") };
            let file = square["proof"][0].as_str().unwrap_or_default();
            writeln!(out, "| {} | {}. [Proof](../{file}) |", title(&states), text(square, "does"))?;
        }
    }
    Ok(out)
}
fn title(words: &str) -> String {
    let mut all = words.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().chain(all).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_square_is_refused() {
        let grid = |squares: &str| {
            format!(
                r#"{{"states": [{{"id": "a"}}, {{"id": "b"}}], "events": [{{"when": "x", "squares": [{squares}]}}]}}"#
            )
        };
        let read = |_: &str| Some("it holds".to_string());
        let both = r#"{"in": ["a", "b"], "does": "y", "proof": ["f", "it holds"]}"#;
        assert!(holes(&grid(both), read).unwrap().is_empty());
        for bad in [
            both.replace(r#""y""#, r#""""#),
            both.replace(r#""y""#, r#"" ""#),
            both.replace(r#""b""#, r#""z""#),
            both.replace(r#""b""#, r#""a""#),
        ] {
            assert!(!holes(&grid(&format!("{both}, {bad}")), read).unwrap().is_empty());
        }
        assert_eq!(holes(&grid(r#"{"in": ["a"], "does": "y", "proof": ["f", "it holds"]}"#), read).unwrap().len(), 1);
        assert_eq!(holes(&grid(&format!("{both}, {both}")), read).unwrap().len(), 2);
        assert_eq!(holes(&grid(r#"{"in": ["a", "b"], "does": "y", "proof": ["f", "gone"]}"#), read).unwrap().len(), 1);
        assert_eq!(holes(&grid(r#"{"in": ["a", "b"], "does": "y"}"#), read).unwrap().len(), 1);
    }
}
