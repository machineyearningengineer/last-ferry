//! `ferry update`. It's the installer from the website, carried inside, so there's one way in and one set of checks.
use crate::VERSION;
use ferry_engine::R;
use std::{
    env,
    process::{Command, ExitCode},
};

const INSTALLER: &str = include_str!("../../site/online/install.sh");

pub(crate) fn run(mut words: impl Iterator<Item = String>) -> R<ExitCode> {
    if VERSION.ends_with("-dev") {
        return Err("you built this one yourself. Update it with `git pull` and `cargo build --release`".into());
    }
    let me = env::current_exe()?.canonicalize()?;
    let mut sh = Command::new("sh");
    sh.arg("-c").arg(INSTALLER).env("FERRY_HAVE", VERSION).env("FERRY_DIR", me.parent().ok_or("I can't find myself")?);
    sh.env_remove("FERRY_TAG").env_remove("FERRY_EDGE");
    while let Some(word) = words.next() {
        match word.as_str() {
            "--edge" => sh.env("FERRY_EDGE", "1"),
            "--only" => sh.env("FERRY_TAG", words.next().ok_or("--only needs a build, such as v0.1.0")?),
            _ => return Err(format!("update doesn't take {word}").into()),
        };
    }
    Ok(if sh.status()?.success() { ExitCode::SUCCESS } else { ExitCode::from(2) })
}
