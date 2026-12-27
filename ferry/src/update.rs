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
    for key in ["FERRY_TAG", "FERRY_EDGE", "FERRY_STABLE", "FERRY_CHECK", "FERRY_RESTORE"] {
        sh.env_remove(key);
    }
    sh.env("FERRY_RUNNING", VERSION);
    let mut choice = false;
    let mut check = false;
    let mut channel = true;
    while let Some(word) = words.next() {
        if word == "--check" && !check {
            check = true;
            sh.env("FERRY_CHECK", "1");
            continue;
        }
        if choice {
            return Err("choose just one of --edge, --stable, --only TAG or --restore".into());
        }
        choice = true;
        match word.as_str() {
            "--restore" => {
                channel = false;
                sh.env("FERRY_RESTORE", "1")
            }
            "--stable" => sh.env("FERRY_STABLE", "1"),
            "--edge" => sh.env("FERRY_EDGE", "1"),
            "--only" => {
                channel = false;
                let tag = words.next().filter(|s| !s.is_empty()).ok_or("--only needs a build, such as v0.1.0")?;
                sh.env("FERRY_TAG", tag)
            }
            _ => return Err(format!("update doesn't take {word}").into()),
        };
    }
    if check && !channel {
        return Err("use --check on its own or with --stable or --edge".into());
    }
    Ok(if sh.status()?.success() { ExitCode::SUCCESS } else { ExitCode::from(2) })
}
