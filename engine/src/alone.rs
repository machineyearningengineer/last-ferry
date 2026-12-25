//! Whether another of your devices keeps its comics in this very folder, like a drive on the network that two computers
//! use. Then its copy and ours are one file, and neither may make room because the other one has it.
//!
//! Nobody can tell that by looking at a file. So each device leaves its number in the folder, and looks for others.
use crate::{R, scan, shelf::Shelf, whoami};
use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, SystemTime},
};

pub(crate) const PLACE: &str = ".ferry-devices";
const SAYS: &str = "One of your devices keeps its comics here, and Ferry looks at this before it makes room. Only delete it if no other device uses this folder, and no program copies it to another computer\n";
const DAY: Duration = Duration::from_secs(86_400);
/// A device that hasn't been here for this long doesn't stop the others from counting on each other.
const LONG: Duration = Duration::from_secs(30 * 86_400);
/// How long a device's number is.
const NUMBER: usize = 32;

/// Leaves this device's number in the folder, and says when that was by the folder's own clock. Once a day is enough,
/// unless it has to be `now`.
pub(crate) fn stay(shelf: &Shelf, me: &str, now: bool) -> R<SystemTime> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = shelf.root.join(PLACE);
    let at = dir.join(me);
    let when = || fs::metadata(&at).and_then(|m| m.modified());
    if let Some(was) = when().ok().filter(|was| !now && was.elapsed().is_ok_and(|ago| ago < DAY)) {
        return Ok(was);
    }
    // Never where a drive should be.
    scan::plugged(shelf)?;
    fs::create_dir(&dir).or_else(|e| if e.kind() == ErrorKind::AlreadyExists { Ok(()) } else { Err(e) })?;
    // A new name in the folder makes a computer on the network read it again, and not from memory.
    let part = dir.join(format!("{me}-{}-{}", process::id(), NEXT.fetch_add(1, Relaxed)));
    fs::write(&part, SAYS)?;
    fs::rename(&part, &at)?;
    Ok(when()?)
}
/// Another device's number in this folder.
pub(crate) struct Seen {
    pub(crate) number: String,
    /// The folder it's in.
    pub(crate) dir: PathBuf,
    /// In the last 30 days. Then what's here may be its copy too.
    pub(crate) lately: bool,
}
/// The other devices that left their number in this folder. One that did so long ago may have been off all that time, so
/// its yes doesn't count. It's an error when that can't be known.
pub(crate) fn alone(shelf: &Shelf, home: &Path, files: &[PathBuf], now: bool) -> R<Vec<Seen>> {
    let (root, me) = (&shelf.root, whoami::device(home)?);
    let (mine, disk) = (stay(shelf, &me, now)?, fs::metadata(root)?.dev());
    // Another device may have opened only a part of this folder, so every folder on the way is looked at.
    let (mut dirs, mut seen) = (BTreeSet::from([root.as_path()]), vec![]);
    for at in files {
        // Another disk inside this folder may be inside somebody else's too, and they'd have left their number there.
        if fs::metadata(at)?.dev() != disk {
            return Err("it's on another disk than the folder".into());
        }
        dirs.extend(at.ancestors().skip(1).take_while(|dir| dir.starts_with(root)));
    }
    for dir in dirs {
        let inside = match fs::read_dir(dir.join(PLACE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            inside => inside?,
        };
        for e in inside {
            let e = e?;
            // A program that copies the folder may call it `.<number>.icloud`, or add a word to it.
            let name = e.file_name().to_string_lossy().into_owned();
            for number in name.split(|c: char| !c.is_ascii_hexdigit()).filter(|n| n.len() == NUMBER && *n != me) {
                let lately = e.metadata()?.modified()? + LONG >= mine;
                seen.push(Seen { number: number.into(), dir: dir.into(), lately });
            }
        }
    }
    Ok(seen)
}
