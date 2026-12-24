//! ferry: opens, checks, shares and copies a folder of comics. Looking, checking and sharing never change your files.
//!
//! This file turns words into one of the actions in `actions.rs` and prints the answer.
mod code;
mod mcp;

use ferry_engine::{
    R,
    actions::{self, ALL, Asked, Kind},
    disk,
    shelf::Shelf,
};
use serde_json::{Map, Value};
use std::{env, io::IsTerminal, path::PathBuf, process::ExitCode, thread};

/// Edge and release builds are told what they are by `ship.yml`. Anything else was built by hand.
pub(crate) const VERSION: &str = match option_env!("FERRY_VERSION") {
    Some(v) => v,
    None => concat!(env!("CARGO_PKG_VERSION"), "-dev"),
};

fn help() -> String {
    let mut out = String::from("ferry ACTION FOLDER\n");
    for a in ALL {
        let musts: String = a.needs.iter().filter(|n| n.must).map(|n| format!("{} ", n.name.to_uppercase())).collect();
        out += &format!("\n  {:<18}{}\n", format!("{} {musts}", a.name).trim_end().to_string(), a.says);
        for n in a.needs.iter().filter(|n| !n.must) {
            out += &format!("    --{:<14}{}\n", n.name, n.says);
        }
    }
    out + "\n  mcp               Let an AI agent do all of this in one folder, over MCP\n  version           Which build this is\n\n  \
           --json            Answer with JSON\n  --data FOLDER     Where Ferry keeps its key and index\n"
}

/// Strangers name their own comics, and a terminal obeys some letters. Those never reach it.
fn tame(text: &str) -> String {
    let tricks =
        |c: char| (c.is_control() && c != '\n') || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.replace(tricks, "")
}

fn run() -> R<ExitCode> {
    let mut words = env::args().skip(1);
    let Some(name) = words.next().filter(|w| !matches!(w.as_str(), "help" | "--help" | "-h")) else {
        print!("{}", help());
        return Ok(ExitCode::SUCCESS);
    };
    if matches!(name.as_str(), "version" | "--version" | "-V") {
        println!("ferry {VERSION}");
        return Ok(ExitCode::SUCCESS);
    }
    let unknown = || format!("I don't know “{name}”\n\n{}", help());
    let needs = match actions::find(&name) {
        Some(a) => a.needs,
        None if name == "mcp" => &[],
        None => return Err(unknown().into()),
    };
    let (mut told, mut plain, mut json, mut home) = (Map::new(), vec![], false, None);
    while let Some(word) = words.next() {
        let Some(option) = word.strip_prefix("--") else {
            plain.push(word);
            continue;
        };
        let mut value = || words.next().ok_or(format!("--{option} needs something after it"));
        match (option, needs.iter().find(|n| n.name == option && !n.must).map(|n| n.kind)) {
            ("json", _) => json = true,
            ("data", _) => home = Some(PathBuf::from(value()?)),
            (_, None) => return Err(format!("{name} doesn't take --{option}\n\n{}", help()).into()),
            (_, Some(Kind::Yes)) => drop(told.insert(option.into(), true.into())),
            (_, Some(Kind::Text)) => drop(told.insert(option.into(), value()?.into())),
            (_, Some(Kind::Number)) => {
                let n: u64 = value()?.parse().map_err(|_| format!("--{option} needs a whole number"))?;
                told.insert(option.into(), n.into());
            }
        }
    }
    let mut plain = plain.into_iter();
    for need in needs.iter().filter(|n| n.must) {
        let word = plain.next().ok_or_else(|| format!("{name} needs a {}\n\n{}", need.name, help()))?;
        told.insert(need.name.into(), Value::String(word));
    }
    let (Some(folder), None) = (plain.next(), plain.next()) else {
        return Err(format!("{name} needs one folder\n\n{}", help()).into());
    };
    let (folder, home) = (PathBuf::from(folder), home.map_or_else(disk::home, Ok)?);
    let Some(action) = actions::find(&name) else {
        let folder = folder.canonicalize().map_err(|_| format!("I can't find {}", folder.display()))?;
        Shelf::keep_open(true);
        let done = mcp::run(&folder, &home);
        Shelf::keep_open(false);
        return done.map(|()| ExitCode::SUCCESS);
    };
    let say = |line: &str| if json { eprintln!("{line}") } else { println!("{}", tame(line)) };
    let answer = action.run(&Asked { folder: &folder, home: &home, told: &told, say: &say })?;
    if json {
        println!("{}", answer.data)
    } else {
        println!("{}", tame(&answer.text));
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
