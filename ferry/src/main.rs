//! ferry: opens, checks, shares and copies a folder of comics. Looking and checking leave files alone. Sharing can automatically repair a damaged file.
//!
//! This file turns words into one of the actions in `actions.rs` and prints the answer.
mod code;
mod help;
mod mcp;
mod script;
mod secret;
mod short;
mod update;

use ferry_engine::{
    R,
    actions::{self, Asked, Kind, Need},
    disk, handover,
    shelf::Shelf,
};
use serde_json::{Map, Value};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    thread,
};

/// Edge and release builds are told what they are by `ship.yml`. Anything else was built by hand.
pub(crate) const VERSION: &str = match option_env!("FERRY_VERSION") {
    Some(v) => v,
    None => concat!(env!("CARGO_PKG_VERSION"), "-dev"),
};

const MCP: &[Need] = &[
    Need { name: "short", kind: Kind::Yes, must: false, says: "Six tools, including scripts" },
    Need { name: "full", kind: Kind::Yes, must: false, says: "One tool for each shelf action" },
];

/// Strangers name their own comics, and a terminal obeys some letters. Those never reach it.
fn tame(text: &str) -> String {
    let tricks =
        |c: char| (c.is_control() && c != '\n') || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.replace(tricks, "")
}

fn run() -> R<ExitCode> {
    let mut words = env::args().skip(1);
    let Some(name) = words.next() else {
        print!("{}", help::hello());
        return Ok(ExitCode::SUCCESS);
    };
    if matches!(name.as_str(), "help" | "--help" | "-h") {
        print!("{}", words.find_map(|w| actions::find(&w)).map_or_else(help::all, help::one));
        return Ok(ExitCode::SUCCESS);
    }
    if matches!(name.as_str(), "version" | "--version" | "-V") {
        println!("ferry {VERSION}");
        return Ok(ExitCode::SUCCESS);
    }
    if name == "update" {
        return update::run(words);
    }
    if name == script::ALONE {
        return script::alone(words);
    }
    let needs = match actions::find(&name) {
        Some(a) => a.needs,
        None if name == "mcp" => MCP,
        None => return Err(format!("I don't know “{name}”. {}", help::after(&name)).into()),
    };
    let (mut told, mut plain, mut secrets, mut json, mut home) = (Map::new(), vec![], vec![], false, None);
    while let Some(word) = words.next() {
        // A shelf's key can begin with two dashes: 43 letters, digits, dashes and underscores. No option is that long.
        let key = word.len() == 43 && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
        let Some(option) = word.strip_prefix("--").filter(|_| !key) else {
            plain.push(word);
            continue;
        };
        let mut value = || words.next().ok_or(format!("--{option} needs something after it"));
        match (option, needs.iter().find(|n| n.name == option && !n.must).map(|n| n.kind)) {
            ("json", _) => json = true,
            ("data", _) => home = Some(PathBuf::from(value()?)),
            (_, None) => return Err(format!("{name} doesn't take --{option}\n\n{}", help::after(&name)).into()),
            (_, Some(Kind::Secret)) => secrets.push(option.to_string()),
            (_, Some(Kind::Yes)) => drop(told.insert(option.into(), true.into())),
            (_, Some(Kind::Text)) => drop(told.insert(option.into(), value()?.into())),
            (_, Some(Kind::Number)) => {
                let n: u64 = value()?.parse().map_err(|_| format!("--{option} needs a whole number"))?;
                told.insert(option.into(), n.into());
            }
        }
    }
    let musts = || needs.iter().filter(|n| n.must && n.kind != Kind::Secret);
    // A discussion folder you look after yourself still comes second. Ferry knows where the talk of a community is.
    let shared = needs.iter().any(|n| n.name == "discussion") && !told.contains_key("discussion");
    if shared && plain.len() == musts().count() + 2 {
        told.insert("discussion".into(), plain.remove(1).into());
    }
    let mut plain = plain.into_iter();
    for need in musts() {
        let word = plain.next().ok_or_else(|| format!("{name} needs a {}\n\n{}", need.name, help::after(&name)))?;
        told.insert(need.name.into(), Value::String(word));
    }
    // A helper has no shelf, so there's no folder to say.
    let folder = plain.next().or_else(|| (name == "helper").then(String::new));
    let (Some(folder), None) = (folder, plain.next()) else {
        return Err(format!("{name} needs one folder\n\n{}", help::after(&name)).into());
    };
    // A draft needs no library. Even looking up the default home can change its permissions.
    let usual = || {
        if name == "feedback" { Ok(PathBuf::new()) } else { disk::home().inspect(|home| disk::shut(home)) }
    };
    let (folder, home) = (PathBuf::from(folder), home.map_or_else(usual, Ok)?);
    let Some(action) = actions::find(&name) else {
        if told.contains_key("short") && told.contains_key("full") {
            return Err("Choose either --short or --full".into());
        }
        let folder = folder.canonicalize().map_err(|_| format!("I can't find {}", folder.display()))?;
        Shelf::keep_open(true);
        let done = mcp::run(&folder, &home, !told.contains_key("full"));
        Shelf::keep_open(false);
        return done.map(|()| ExitCode::SUCCESS);
    };
    for need in needs.iter().filter(|n| n.kind == Kind::Secret && (n.must || secrets.iter().any(|s| s == n.name))) {
        told.insert(need.name.into(), secret::ask(need.name, (name == "feedback").then_some(need.says))?.into());
    }
    // Nobody may be reading any more, as in `ferry pack … | head`. The work still gets finished.
    let say = |line: &str| {
        let _ = if json { writeln!(io::stderr(), "{line}") } else { writeln!(io::stdout(), "{}", tame(line)) };
    };
    let answer = action.run(&Asked { folder: &folder, home: &home, told: &told, say: &say })?;
    if json {
        writeln!(io::stdout(), "{}", answer.data)?;
    } else if answer.stay && handover::took_over() {
        println!("Now ferry {VERSION}. Your page is at {}", answer.data["page"].as_str().unwrap_or_default());
    } else {
        say(&answer.text);
        if name == "pair" && std::io::stdout().is_terminal() {
            let code = answer.data["link"].as_str().and_then(code::drawn).unwrap_or_default();
            println!("\nOr point your phone’s camera at this. It needs the app.\n\n{code}");
        }
    }
    if answer.stay {
        loop {
            thread::park();
        }
    }
    Ok(if answer.well { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("{}", tame(&e.to_string()));
        ExitCode::from(2)
    })
}
