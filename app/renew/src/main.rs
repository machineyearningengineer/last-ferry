//! `ferry-keeper APP PROGRAM [ARGUMENTS]`. Waits for the app that started it to close, changes it for the one waiting
//! beside it, and stays until one of them has started. The app starts it. Nobody else needs to.
use ferry_renew::{Opening, Place, R};
use std::{
    env,
    ffi::OsStr,
    io::{Read, stdin},
    path::PathBuf,
    process::{Command, ExitCode},
    sync::mpsc,
    thread,
    time::Duration,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
fn run() -> R<()> {
    let mut told = env::args_os().skip(1);
    let (Some(app), Some(program)) = (told.next(), told.next()) else {
        return Err("Ferry starts this by itself when it restarts into a new version".into());
    };
    let (place, program) = (Place::new(&PathBuf::from(app))?, PathBuf::from(program));
    // The first start of a new version may rebuild its index, and the screens themselves give up on that after a minute.
    let [patience, settle] = [120, 10].map(Duration::from_secs);
    let opening = Opening { program, args: told.collect(), patience, settle };
    // The app holds the other end, and the system closes it however the app ends.
    let (gone, went) = mpsc::channel();
    thread::spawn(move || {
        drop(stdin().read_to_end(&mut vec![]));
        gone.send(()).ok();
    });
    if went.recv_timeout(Duration::from_secs(60)).is_err() {
        return Ok(()); // it's still open, so nothing may move
    }
    let Some(held) = place.lock(Duration::from_secs(10)) else { return Ok(()) };
    place.keep(&opening, &mut |_| {})?;
    drop(held);
    // Opened like this it can be behind other windows. Asking for it again only brings it to the front.
    if !opening.args.iter().any(|arg| arg == OsStr::new("--exact-background")) {
        Command::new("/usr/bin/open").arg(&place.app).status()?;
    }
    Ok(())
}
