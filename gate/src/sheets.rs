//! How anything opens over a page: one bar, one menu, one sheet that moves through stages, and one main button at a time.

/// What keeps a page alive that loaded, or changed, behind another. The note above the pages in app.contract says why.
pub(crate) const OFF: &str = "inert=(e.id != top(nav).id || front == \"menu\")";

/// Everything in the app's screens that would open or name a sheet in a way of its own. `all` is every screen and its words.
pub(crate) fn astray(all: &[(String, String)]) -> Vec<String> {
    let Some((_, app)) = all.iter().find(|(path, _)| path == "app/app.contract") else { return vec![] };
    let sheets: Vec<&str> = app.lines().filter_map(sheet).collect();
    let mut wrong = vec![];
    let titles = app.lines().find(|l| l.starts_with("fn sheet_title")).unwrap_or_default();
    // These two take their name from what they're about, or from what was scanned.
    let own = ["contents", "editions", "join"];
    for name in sheets.iter().filter(|n| !own.contains(n) && !titles.contains(&format!("case \"{n}\""))) {
        wrong.push(format!("app/app.contract has no title for the sheet “{name}”. Add it to `sheet_title`"));
    }
    for (path, text) in all {
        let mut action = "";
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            let code = line.trim_start();
            if let Some(name) = code.strip_prefix("action ") {
                action = name.split(['(', ':']).next().unwrap_or_default();
            }
            let goes = ["push(", "replace("].iter().any(|go| code.contains(go));
            let to = |name: &&&str| code.contains(&format!("path(\"{name}\""));
            // A link from outside opens the app on its sheet.
            if goes && action != "openSheet" && action != "follow" && sheets.iter().any(|s| to(&s)) {
                wrong.push(format!("{path}:{} opens a sheet by itself. There's `openSheet`", n + 1));
            }
            // The reader's drawer isn't a sheet, and has the one top of its own.
            let tops = ["app/look/parts.contract", "app/app.contract", "app/screens/drawer.contract"];
            if !tops.contains(&path.as_str()) && code.starts_with("Head(") {
                wrong.push(format!("{path}:{} draws the top of a sheet. The sheet already has one", n + 1));
            }
            if code.starts_with("header(") && !under_mac(text, n) {
                wrong.push(format!("{path}:{} gives a phone Apple's bar, which freezes it. There's `TopBar`", n + 1));
            }
        }
        for (n, _) in
            text.lines().enumerate().filter(|(_, l)| l.contains("navigationKey=`${e.id}`") && !l.contains(OFF))
        {
            wrong.push(format!(
                "{path}:{} is a page that stops answering once you come back to it. Give it `{OFF}`",
                n + 1
            ));
        }
        wrong.extend(rivals(text).into_iter().map(|n| format!("{path}:{n} is a second main button. Make it `Plain`")));
    }
    wrong
}

/// The hop on the front page and the one in the app are the same numbers, written the way each language likes them.
pub(crate) fn hop(site: &str, app: &str) -> Option<String> {
    let steps = |text: &str| -> Vec<String> {
        let rows = text.lines().filter_map(|l| Some(l[l.find("[[0")?..=l.rfind("]]")? + 1].to_string()));
        rows.map(|l| l.replace("[.", "[0.").replace(" .", " 0.")).collect()
    };
    let (site, app) = (steps(site), steps(app));
    (site.len() != 3 || site != app).then(|| {
        "The boat hops one way in site/hop.js and another in app/modules/ferry/apple/Boat.swift. Make them the same"
            .into()
    })
}

/// The name of a sheet, from its line among the routes.
fn sheet(line: &str) -> Option<&str> {
    let (name, rest) = line.trim_start().split_once(" \"/")?;
    (rest.contains(" modal") && name.bytes().all(|b| b.is_ascii_lowercase())).then_some(name)
}
pub(crate) fn deep(line: &str) -> usize {
    line.len() - line.trim_start().len()
}
/// Whether the block a line is in belongs to a Mac.
fn under_mac(text: &str, n: usize) -> bool {
    let lines: Vec<&str> = text.lines().take(n + 1).collect();
    let above = lines[..n].iter().rev().find(|l| !l.trim().is_empty() && deep(l) < deep(lines[n]));
    above.is_some_and(|l| l.trim() == "if mac:")
}
/// Main buttons that show at the same time as one before them, side by side in the same block.
fn rivals(text: &str) -> Vec<usize> {
    let mut open: Vec<usize> = vec![];
    let mut found = vec![];
    for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let here = deep(line);
        open.retain(|d| *d <= here);
        if line.trim_start().starts_with("Go(") {
            if open.contains(&here) {
                found.push(n + 1);
            }
            open.push(here);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "routes nav:\n  home \"/\"\n  add \"/add\" modal detents=\"large\"\nfn sheet_title(name: string) -> string = match name { case \"add\" => \"Add\" }\n";
    fn said(path: &str, more: &str) -> Vec<String> {
        let app = if path == "app/app.contract" { format!("{APP}{more}") } else { APP.to_string() };
        let mut all = vec![("app/app.contract".to_string(), app)];
        if path != "app/app.contract" {
            all.push((path.to_string(), more.to_string()));
        }
        astray(&all)
    }

    #[test]
    fn a_sheet_opens_one_way() {
        assert!(
            said("app/app.contract", "  action openSheet(a: string):\n    nav = push(nav, path(\"add\"))").is_empty()
        );
        assert_eq!(said("app/screens/a.contract", "  action go:\n    nav = push(nav, path(\"add\"))").len(), 1);
        assert!(said("app/screens/a.contract", "  action go:\n    nav = push(nav, path(\"home\"))").is_empty());
        assert_eq!(said("app/screens/a.contract", "  view:\n    Head(says=\"Add\")").len(), 1);
        assert_eq!(said("app/app.contract", "  gone \"/gone\" modal").len(), 1);
    }
    #[test]
    fn a_covered_page_says_it_is_off() {
        let page = "  column(navigationKey=`${e.id}`, OFF gap=8):";
        assert_eq!(said("app/screens/a.contract", &page.replace("OFF ", "")).len(), 1);
        assert!(said("app/screens/a.contract", &page.replace("OFF", &format!("{OFF},"))).is_empty());
    }
    #[test]
    fn only_a_mac_has_the_bar_of_its_window() {
        assert!(said("app/app.contract", "    if mac:\n      header(gap=8):").is_empty());
        assert_eq!(said("app/app.contract", "    column():\n      header(gap=8):").len(), 1);
    }
    #[test]
    fn a_block_has_one_main_button() {
        assert_eq!(rivals("  Go(a)\n  text(b)\n  Go(c)"), [3]);
        assert!(rivals("  if a:\n    Go(a)\n  else:\n    Go(c)").is_empty());
        assert!(rivals("  column():\n    Go(a)\n  Go(c)").is_empty());
    }
    #[test]
    fn the_boat_hops_the_same_way_everywhere() {
        let site = "  hull: [[0, 0], [.1, .74]],\n  crate: [[0, 1]],\n  lamp: [[0, 2]]";
        let app = "hull = [[0, 0], [0.1, 0.74]]\ncrate = [[0, 1]]\nlamp = [[0, 2]]";
        assert_eq!(hop(site, app), None);
        assert!(hop(site, &app.replace("0.74", "0.75")).is_some());
        assert!(hop("", "").is_some());
    }
}
