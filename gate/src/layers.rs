//! What's in front of a page: one thing at a time, and only App draws it. Anything else over a whole page can be left there, and then it
//! takes every click.

use crate::sheets::{OFF, deep};

/// The last block in the window. Every menu is in here.
const HOST: &str = "if front == \"menu\":";

/// What may lie over something outside that block, and why. Each is found by the words on its line.
const KNOWN: &[(&str, &str, &str)] = &[
    ("app/app.contract", "navigationKey=`${e.id}`", "a page"),
    ("app/app.contract", "\"keys-two\" : \"keys-first\"", "a line that shows which side the keys go to"),
    ("app/app.contract", "testId=\"docked\"", "the left rail, beside the shelf"),
    ("app/app.contract", "testId=\"chapter-rail\"", "the right rail, beside the chapters"),
    ("app/app.contract", "testId=\"peek-away\"", "puts the left drawer away, and goes when it does"),
    ("app/look/menu.contract", "testId=\"dismiss-menu\"", "closes the menu"),
    ("app/look/menu.contract", "id=\"menu-panel\"", "the menu"),
    ("app/look/notice.contract", "pointer-events=\"none\"", "the notice"),
    ("app/look/edge.contract", "role=\"separator\"", "a rail's edge, 16 wide"),
    (
        "app/screens/deeper.contract",
        "testId=\"drawer-further\"",
        "a step further into the reader's drawer, and no bigger than it",
    ),
    ("app/screens/first.contract", "testId=\"first\"", "the first start, which is the page"),
    ("app/screens/notes.contract", "testId=\"desk\"", "writing on a page. Escape leaves it"),
    ("app/screens/panes.contract", "testId=\"side-two\"", "the second side"),
    ("app/screens/panes.contract", "testId=\"two-drop\"", "where a drag lands, only during the drag"),
    ("app/screens/reader.contract", "pointer-events=(typing && !mac", "the bars, while you type a page on a phone"),
    ("app/screens/reader.contract", "testId=\"drawer-away\"", "puts the reader's drawer away, and goes when it does"),
    ("app/screens/reader.contract", "testId=\"book\"", "the comic, which is the page"),
    ("app/screens/series.contract", "testId=\"fold\"", "the bar a long list folds into"),
    ("app/screens/two.contract", "testId=\"side-reader\"", "the comic on the second side"),
];

/// Everything in the app's screens that lies over something, or holds it still, without being on the list. `all` is every screen and its words.
pub(crate) fn loose(all: &[(String, String)]) -> Vec<String> {
    let Some((_, app)) = all.iter().find(|(path, _)| path == "app/app.contract") else { return vec![] };
    let app: Vec<&str> = app.lines().collect();
    let host = app.iter().position(|l| l.trim() == HOST).unwrap_or(app.len());
    let host_ends = (host + 1..app.len())
        .find(|n| !app[*n].trim().is_empty() && deep(app[*n]) <= deep(app[host]))
        .unwrap_or(app.len());
    let mut wrong = vec![];
    if host_ends < app.len() && deep(app[host_ends]) == deep(app[host]) {
        wrong.push(format!(
            "app/app.contract:{} is drawn after the menus, so it could cover one. Put it before `{HOST}`",
            host_ends + 1
        ));
    }
    for (path, text) in all {
        let lines: Vec<&str> = text.lines().collect();
        let mut component = "";
        for (n, line) in lines.iter().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if let Some(name) = code.strip_prefix("component ") {
                component = name.trim_end_matches(':');
            }
            let hosted = path == "app/app.contract" && (host..host_ends).contains(&n);
            let known = hosted || KNOWN.iter().any(|(p, words, _)| p == path && line.contains(words));
            let at = format!("{path}:{}", n + 1);
            if line.contains("z-index=") && !known && !among(&lines, n) {
                wrong.push(format!("{at} puts itself in front with a z-index. App decides what's in front"));
            }
            if fills(line) && !known && !in_a_box(&lines, n) {
                wrong.push(format!(
                    "{at} covers the whole page, and takes its clicks. Make it a menu, a sheet or a notice"
                ));
            }
            if line.contains("inert=") && !line.contains(OFF) && !line.contains("inert=behind") {
                wrong.push(format!("{at} stops something answering by itself. Only `front` does that"));
            }
            let menu = code.split('(').next().is_some_and(|w| {
                w.ends_with("Menu") && w.starts_with(char::is_uppercase) && !w.contains(' ') && code.contains('(')
            });
            if menu && !hosted && !component.ends_with("Menu") {
                wrong.push(format!("{at} draws a menu of its own. They're all under `{HOST}` in app/app.contract"));
            }
            for name in opened(code).filter(|name| {
                !app[host.min(app.len())..host_ends].iter().any(|l| l.contains(&format!("menu == \"{name}\"")))
            }) {
                wrong.push(format!("{at} opens the menu “{name}”, and nothing draws it. The page would stop answering with nothing in front"));
            }
        }
    }
    wrong
}

/// Whether it's as big as what it's in, and a click on it goes no further.
fn fills(line: &str) -> bool {
    let all = ["left=0", "right=0", "top=0", "bottom=0"].iter().all(|side| line.contains(side));
    line.contains("position=\"absolute\"")
        && (line.contains("inset=0") || all)
        && !line.contains("pointer-events=\"none\"")
}

/// Whether it only comes before its neighbours in a box of their own.
fn among(lines: &[&str], n: usize) -> bool {
    let first = ["z-index=1,", "z-index=1)"].iter().any(|z| lines[n].contains(z));
    first && (lines[n].contains("position=\"relative\"") || in_a_box(lines, n))
}

/// Whether what it's in has a place and a size of its own, so filling that is all it can do.
fn in_a_box(lines: &[&str], n: usize) -> bool {
    let mut here = deep(lines[n]);
    for line in lines[..n].iter().rev().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//")) {
        if deep(line) >= here {
            continue;
        }
        here = deep(line);
        let word = line.trim_start().split([' ', ':', '(']).next().unwrap_or_default();
        if !["if", "elif", "else", "for", "match", "case", "some", "none"].contains(&word) {
            return ["position=\"relative\"", "position=\"absolute\"", "aspect-ratio="]
                .iter()
                .any(|box_| line.contains(box_));
        }
    }
    false
}

/// The menus a line opens by name.
fn opened(code: &str) -> impl Iterator<Item = &str> {
    ["showMenu(\"", "openAt(\"", "toggleMenu(\"", "menuByKey(\""]
        .into_iter()
        .flat_map(|call| code.split(call).skip(1))
        .filter_map(|rest| rest.split('"').next())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "component App:\n  view:\n    main():\n      MORE\n      if front == \"menu\":\n        if menu == \"new\":\n          AddMenu(wide=2)\n";
    fn said(path: &str, more: &str) -> usize {
        let app = APP.replace("MORE", if path == "app/app.contract" { more } else { "" });
        let mut all = vec![("app/app.contract".to_string(), app)];
        if path != "app/app.contract" {
            all.push((path.to_string(), format!("component A:\n  view:\n    {more}\n")));
        }
        loose(&all).len()
    }

    #[test]
    fn nothing_puts_itself_in_front() {
        assert_eq!(said("app/screens/a.contract", "column(z-index=5)"), 1);
        assert_eq!(said("app/screens/a.contract", "column(position=\"relative\", z-index=1)"), 0);
        assert_eq!(said("app/app.contract", "column(z-index=5)"), 1);
        assert_eq!(said("app/app.contract", "column(navigationKey=`${e.id}`, z-index=1)"), 0);
    }
    #[test]
    fn nothing_covers_a_page() {
        let over = "button(press=go, position=\"absolute\", inset=0)";
        assert_eq!(said("app/screens/a.contract", over), 1);
        assert_eq!(said("app/screens/a.contract", "row(position=\"absolute\", top=0, left=0, right=0, bottom=0)"), 1);
        assert_eq!(said("app/screens/a.contract", "row(position=\"absolute\", inset=0, pointer-events=\"none\")"), 0);
        assert_eq!(
            said("app/screens/a.contract", &format!("row(position=\"relative\"):\n      if a:\n        {over}")),
            0
        );
        assert_eq!(said("app/screens/a.contract", &format!("row():\n      if a:\n        {over}")), 1);
    }
    #[test]
    fn only_front_holds_a_page_still() {
        assert_eq!(said("app/screens/a.contract", "column(inert=busy)"), 1);
        assert_eq!(said("app/app.contract", &format!("column({OFF})")), 0);
    }
    #[test]
    fn menus_are_drawn_in_one_place() {
        assert_eq!(said("app/screens/a.contract", "Menu(says=\"More\")"), 1);
        assert_eq!(said("app/app.contract", "AddMenu(wide=2)"), 1);
        assert_eq!(said("app/look/a.contract", "row()\n\ncomponent OneMenu:\n  view:\n    Menu(says=\"More\")"), 0);
        let after =
            vec![("app/app.contract".to_string(), format!("{}      text(\"over\")\n", APP.replace("MORE", "")))];
        assert_eq!(loose(&after).len(), 1);
    }
    #[test]
    fn a_menu_that_opens_is_drawn() {
        assert_eq!(said("app/screens/a.contract", "button(press=showMenu(\"new\"))"), 0);
        assert_eq!(said("app/screens/a.contract", "button(press=showMenu(\"old\"))"), 1);
    }
}
