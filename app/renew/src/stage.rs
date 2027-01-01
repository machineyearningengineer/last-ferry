//! Takes a new app in. It's only ever put beside the old one, and only once every check has passed.
use crate::{
    R,
    place::{Lock, Place, about, exchange, seal, tool, whole},
};
use ferry_renewal::{Build, Journal, Phase};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// The ZIP, and the app that comes out of it, which is about three times as big.
const ROOM: u64 = 4;

/// Takes in `from`, which should be the ZIP that `build` promises. If anything's wrong nothing is kept, and the app you
/// have stays as it was. `_held` shows that nobody else is doing the same.
pub fn take(place: &Place, build: &Build, from: impl Read, _held: &Lock) -> R<()> {
    let arriving = place.arriving();
    if arriving.exists() {
        fs::remove_dir_all(&arriving)?;
    }
    let done = fill(place, build, from, &arriving);
    let cleared = if arriving.exists() { fs::remove_dir_all(&arriving) } else { Ok(()) };
    done?;
    Ok(cleared?)
}
fn fill(place: &Place, build: &Build, from: impl Read, arriving: &Path) -> R<()> {
    let free = rustix::fs::statvfs(&place.dir)?;
    if free.f_bavail.saturating_mul(free.f_frsize) < build.bytes.saturating_mul(ROOM) {
        return Err("There isn’t enough room on your disk for the update. Nothing was changed".into());
    }
    let mine = seal(&place.app).ok_or("This Ferry has no signature, so it can’t be updated")?;
    let have = about(&place.app, "FerryVersion").ok_or("This Ferry doesn’t know its own version")?;
    fs::create_dir(arriving)?;
    // Not every kind of disk can do this, and it's better to know now.
    let two = ["one", "two"].map(|name| arriving.join(name));
    two.iter().try_for_each(fs::create_dir)?;
    exchange(&two[0], &two[1]).map_err(|_| "Ferry can’t be updated on this kind of disk. Move it to your Mac’s own")?;
    two.iter().try_for_each(fs::remove_dir)?;
    let zip = arriving.join("app.zip");
    fetch(build, from, &zip).map_err(full)?;
    let out = arriving.join("out");
    // The ZIP is exactly the one that was signed, so what's inside isn't a stranger's.
    tool("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_ref(), out.as_ref()])
        .ok_or("The update couldn’t be unpacked. Your disk may be full. Nothing was changed")?;
    fs::remove_file(&zip)?;
    let all: Vec<_> = fs::read_dir(&out)?.collect::<Result<_, _>>()?;
    let [app] = all.as_slice() else { return Err("The update isn’t one app. Nothing was changed".into()) };
    let app = app.path();
    let odd = || "The update isn’t the app it says it is. Nothing was changed";
    if !fs::symlink_metadata(&app)?.is_dir() || !whole(&app) {
        return Err(odd().into());
    }
    let theirs = seal(&app).ok_or_else(odd)?;
    // Once Apple knows who signs Ferry, nobody else's can follow it.
    let same = theirs.id == mine.id && (mine.team.is_none() || theirs.team == mine.team) && theirs.print != mine.print;
    if !same || about(&app, "FerryVersion").as_deref() != Some(&build.version) {
        return Err(odd().into());
    }
    let before = place.read();
    let failed = before.map(|j| j.failed).unwrap_or_default();
    let beside = place.beside();
    if beside.exists() {
        // What's there is an older one than the one you're using, or an update you never opened.
        fs::remove_dir_all(&beside)?;
    }
    fs::rename(&app, &beside)?;
    place.save_room()?;
    place.write(&Journal::new([&mine.print, &have], [&theirs.print, &build.version], failed))
}
/// Every byte that was promised, and not one more.
fn fetch(build: &Build, from: impl Read, to: &Path) -> std::io::Result<()> {
    let wrong = |why: &str| std::io::Error::other(why.to_string());
    let mut file = OpenOptions::new().create_new(true).write(true).mode(0o600).open(to)?;
    let (mut from, mut sum, mut got) = (from.take(build.bytes + 1), Sha256::new(), 0u64);
    let mut some = vec![0; 1 << 16];
    loop {
        let n = match from.read(&mut some) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            n => n.map_err(|_| wrong("The download stopped halfway. Nothing was changed"))?,
        };
        let Some(part) = some.get(..n).filter(|part| !part.is_empty()) else { break };
        file.write_all(part)?;
        sum.update(part);
        got += n as u64;
    }
    if got < build.bytes {
        return Err(wrong("The download stopped halfway. Nothing was changed"));
    }
    let print: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got > build.bytes || print != build.print.to_string() {
        return Err(wrong("The download isn’t what Ferry signed. Nothing was changed"));
    }
    file.sync_all()
}
fn full(e: std::io::Error) -> Box<dyn std::error::Error + Send + Sync> {
    if e.kind() == std::io::ErrorKind::StorageFull { "Your disk is full. Nothing was changed".into() } else { e.into() }
}
/// Whether there's an update that only needs the app to restart.
pub(crate) fn waiting(journal: &Journal) -> Option<&str> {
    let [_, version] = &journal.to;
    matches!(journal.phase, Phase::Staged | Phase::Swapping).then_some(version)
}
