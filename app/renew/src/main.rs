//! `ferry-keeper APP PROGRAM CHANNEL [ARGUMENTS]`. Waits for the app that started it to close, changes it for the one waiting
//! beside it, and stays until one of them has started. The app starts it. Nobody else needs to.
use ferry_renew::{Show, help};
use std::{
    env,
    ffi::OsStr,
    process::{Child, Command, ExitCode},
};

/// Said when there's nothing left to open. Nobody else is there to say it.
const STUCK: [&str; 2] = [
    "Ferry didn’t start, and the version before it is damaged",
    "Get Ferry again from lastferry.page. Your comics, notes and places are safe.",
];
/// Said while the version before waits for its turn.
const WAITING: [&str; 2] = [
    "Ferry didn’t start, and another Ferry is open",
    "Close the other one. Then the version you had before opens by itself.",
];
/// The words are handed over as they are, so none of them can be taken for part of the script.
const ALERT: [&str; 6] =
    ["-e", "on run told", "-e", "display alert (item 1 of told) message (item 2 of told) as critical", "-e", "end run"];

fn main() -> ExitCode {
    // An app that was told to stay behind others isn't brought forward.
    let behind = env::args_os().any(|arg| arg == OsStr::new("--exact-background"));
    // What was said about another Ferry. Nobody has to answer it, and it goes away once that one has closed.
    let mut said: Option<Child> = None;
    let mut show = |app: &OsStr, what: Show| {
        let mut with = match what {
            // It's open already, so this only brings it to the front.
            Show::Front => Command::new("/usr/bin/open"),
            Show::Waiting | Show::Stuck => Command::new("/usr/bin/osascript"),
        };
        match what {
            Show::Front => with.arg(app),
            Show::Waiting => with.args(ALERT).args(WAITING),
            Show::Stuck => with.args(ALERT).args(STUCK),
        };
        hush(&mut said);
        if behind {
            return;
        }
        if what == Show::Waiting {
            said = with.spawn().ok();
        } else {
            drop(with.status());
        }
    };
    let done = help(env::args_os().skip(1), &mut show);
    hush(&mut said);
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
fn hush(said: &mut Option<Child>) {
    if let Some(mut said) = said.take() {
        drop(said.kill());
        drop(said.wait());
    }
}
