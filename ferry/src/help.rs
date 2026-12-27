//! What to type. The start is short, and everything else is one step away.
use ferry_engine::actions::{self, ALL, Action, Kind, Need};
use std::{env, io::IsTerminal};

const SAIL: &str = "\u{1b}[38;5;221m";
const QUIET: &str = "\u{1b}[2m";
const PLAIN: &str = "\u{1b}[0m";

/// What most people do first. Each has to be something Ferry can really do, and a test keeps it so.
const START: [(&str, &str); 4] = [
    ("share ~/Comics", "Read them in your browser"),
    ("copy 'LINK' ~/Comics", "Keep a copy of somebody’s shelf"),
    ("pair ~/Comics", "Add another device of yours"),
    ("mcp ~/Comics", "Let an AI agent help"),
];

/// Colours only for a person at a terminal who hasn't asked for none.
fn colours() -> bool {
    std::io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

/// `ferry` on its own.
pub(crate) fn hello() -> String {
    let (sail, quiet, plain) = if colours() { (SAIL, QUIET, PLAIN) } else { ("", "", "") };
    let start: String = START.iter().map(|(what, why)| format!("  ferry {what:<24}{quiet}{why}{plain}\n")).collect();
    format!(
        "\n   █████▌{sail}▐██{plain}\n   █████ {sail}███{plain}\n  ▄▄▄▄▄▄▄▄▄▄▄   Your library is yours.\n  ▜█████████▛   Read saved comics offline.\n\n\
         {start}\n  ferry {:<24}{quiet}Everything it can do{plain}\n\n\
         Your files stay where they are. Nothing leaves this computer until you say so.\n",
        "help"
    )
}

/// One action, and what it can be told.
pub(crate) fn one(a: &Action) -> String {
    let asks = |n: &&Need| n.must && n.kind == Kind::Secret;
    let musts: String =
        a.needs.iter().filter(|n| n.must && !asks(n)).map(|n| format!("{} ", n.name.to_uppercase())).collect();
    let mut out = format!("  {:<17} {}\n", format!("{} {musts}", a.name).trim_end(), a.says);
    for n in a.needs.iter().filter(asks) {
        if a.name == "feedback" {
            out += "    ferry feedback . --json
    Enter what happened first. Add one line per selected answer in the order shown.
";
            continue;
        }
        out += &format!("    It asks for the {}, so that stays out of the command. {}\n", n.name, n.says);
    }
    for n in a.needs.iter().filter(|n| !n.must) {
        let suffix = if a.name == "feedback" && n.kind == Kind::Text { " NAME" } else { "" };
        out += &format!("    --{:<14}{}\n", format!("{}{suffix}", n.name), n.says);
    }
    out
}

/// All of it.
pub(crate) fn all() -> String {
    let each: Vec<String> = ALL.iter().map(one).collect();
    format!(
        "ferry ACTION FOLDER\n\n{}\n  mcp               Let an AI agent work in one folder, over MCP. It can't pair devices, invite someone, connect a server, exchange reading progress, approve a script or touch your spare code\n    --short         Six tools (the default). Allow reading records separately from removals and downloads. You approve a script’s changes\n    --full          One tool per shelf action, without scripts\n  \
         help ACTION       One action on its own\n  version           Which build this is\n  update            Get the newest one. Whatever you're sharing carries on with it by itself\n    --check         Compare versions without downloading a build\n    --edge          Include Edge previews\n    --stable        Stable only. Stay put if unavailable or older\n    --restore       Return to the saved CLI offline\n    --only TAG      One particular build, such as v0.1.0. It can be an older one\n\n  \
         --json            Answer with JSON\n  --data FOLDER     Where Ferry keeps its key and index\n",
        each.join("\n")
    )
}

/// What to say after somebody got one wrong. Only the part they need.
pub(crate) fn after(name: &str) -> String {
    actions::find(name).map_or_else(|| "`ferry help` lists everything it can do".into(), one)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_only_offers_what_ferry_can_do() {
        for (what, _) in START {
            let name = what.split(' ').next().unwrap_or_default();
            assert!(name == "mcp" || ALL.iter().any(|a| a.name == name), "{name}");
        }
        assert!(hello().lines().count() < 20, "the start should fit on any screen");
        assert!(hello().lines().all(|l| l.chars().count() <= 80), "and in any window");
    }
}
