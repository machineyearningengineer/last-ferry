//! Everything we ask the computer itself for: bytes in a file, a new key, and how much room is left.
use crate::R;
use ferry_core::{SecretKey, archive::Source};
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

/// Only a missing list is empty. Never print a row: it may contain a password or invitation.
pub(crate) fn saved(at: &Path, what: &str, valid: impl Fn(&serde_json::Value) -> bool) -> R<Vec<serde_json::Value>> {
    let raw = match fs::read(at) {
        Ok(raw) => raw,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && fs::symlink_metadata(at).is_err_and(|m| m.kind() == std::io::ErrorKind::NotFound) =>
        {
            return Ok(vec![]);
        }
        Err(e) => return Err(format!("I can't read {}: {e}", at.display()).into()),
    };
    serde_json::from_slice::<Vec<_>>(&raw)
        .ok()
        .filter(|rows| rows.iter().all(valid))
        .ok_or_else(|| format!("The {what} is damaged. Check {}", at.display()).into())
}

/// A small file that Ferry wrote itself. The folder may be on a drive that isn't only ours, so it can be anything by now.
pub(crate) fn short(at: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let (file, mut raw) = (File::open(at)?, vec![]);
    std::io::Read::read_to_end(&mut std::io::Read::take(file, most + 1), &mut raw)?;
    if raw.len() as u64 > most { Err(std::io::ErrorKind::FileTooLarge.into()) } else { Ok(raw) }
}

/// An open file that the core can read from.
pub(crate) struct Bytes<'a>(pub(crate) &'a File, pub(crate) u64);
impl Source for Bytes<'_> {
    fn size(&self) -> u64 {
        self.1
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        // Asked before there's room made for it, because a file can claim to hold anything.
        start.checked_add(count).filter(|end| *end <= self.1)?;
        let mut b = vec![0; usize::try_from(count).ok()?];
        self.0.read_exact_at(&mut b, start).ok()?;
        Some(b)
    }
}

mod mac;

/// Resolve the app's historical Mac path, leaving custom and phone homes alone.
pub fn app_home(home: PathBuf) -> R<PathBuf> {
    if cfg!(target_os = "macos") { mac::app_home(home) } else { Ok(home) }
}

pub(crate) fn sharing(home: &Path) -> R<()> {
    if cfg!(target_os = "macos") { mac::sharing(home) } else { Ok(()) }
}

/// Where Ferry keeps its key and index, unless you say otherwise.
pub fn home() -> R<PathBuf> {
    let home = std::env::home_dir().ok_or("I can't find your home folder. Use --data")?;
    Ok(if cfg!(target_os = "macos") {
        mac::choose(&home.join("Library/Application Support"), false)?
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from).join("ferry")
    })
}
/// Makes the folder Ferry keeps its things in, if it isn't there yet. What you read is in it, so only you can open it.
pub(crate) fn make(home: &Path) -> R<()> {
    Ok(fs::DirBuilder::new().recursive(true).mode(0o700).create(home)?)
}
/// Makes sure nobody else can read an index or what you've read, even in a folder other people can look in. A code for
/// pairing is in the index while it's on the screen. SQLite gives the files beside it the same rights.
pub(crate) fn only_yours(at: &Path) -> R<()> {
    fs::OpenOptions::new().append(true).create(true).mode(0o600).open(at)?;
    for end in ["", "-wal", "-shm"] {
        let mut name = at.as_os_str().to_owned();
        name.push(end);
        if fs::metadata(&name).is_ok_and(|m| m.permissions().mode() & 0o077 != 0) {
            fs::set_permissions(&name, fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(())
}
/// Shuts one that's already there to everybody else. Older versions left it open. This is only for Ferry's usual place or an
/// app's own: a folder somebody named may be shared on purpose.
pub fn shut(home: &Path) {
    let open = fs::metadata(home).is_ok_and(|m| m.permissions().mode() & 0o077 != 0);
    if open && let Err(e) = fs::set_permissions(home, fs::Permissions::from_mode(0o700)) {
        eprintln!("ferry: other people on this computer can look in {}: {e}", home.display());
    }
}
/// This ferry's own key. Made once, and only you can read the file. The spare code it came from is beside it until you move
/// it somewhere safer.
pub(crate) fn key(home: &Path) -> R<SecretKey> {
    let at = home.join("key");
    // The first test versions had keys that couldn't be replaced. Nobody should be kept out of their own comics for that, so
    // an old one is set aside and a new one is made.
    let none = || !at.exists() || fs::metadata(&at).is_ok_and(|m| matches!(m.len(), 32 | 64));
    if none() {
        make(home)?;
        // Two programs that start together must not both make one, or the spare code could belong to the other one's key.
        let _turn = turn(home, "key")?;
        if none() {
            new_key(home)?;
        }
    }
    SecretKey::read(&fs::read(&at)?).ok_or_else(|| "The key file is damaged".into())
}
fn new_key(home: &Path) -> R<()> {
    let mut spare = [0; 32];
    getrandom::fill(&mut spare).map_err(|_| "couldn't make a key")?;
    // A spare code with no key may be the only way back to somebody's old name.
    if home.join("spare").exists() {
        fs::rename(home.join("spare"), free_name(home, "spare-old"))?;
    }
    secret(&home.join("spare"), &spare)?;
    keep(home, &SecretKey::cut(&spare, 0).ok_or("couldn't make a key")?)
}
/// Puts a key in place. One that was already there is set aside.
pub(crate) fn keep(home: &Path, key: &[u8]) -> R<()> {
    make(home)?;
    let at = home.join("key");
    if let Some(was) = fs::read(&at).ok().filter(|was| was != key) {
        secret(&free_name(home, "key-old"), &was)?;
    }
    secret(&at, key)
}
/// A name nothing has yet, so setting one thing aside never loses another.
pub(crate) fn free_name(home: &Path, name: &str) -> PathBuf {
    let all = std::iter::once(home.join(name)).chain((2..).map(|n| home.join(format!("{name}-{n}"))));
    all.into_iter().find(|at| !at.exists()).unwrap_or_else(|| home.join(name))
}
/// Waits until no other program is changing this file. Ours until it's dropped.
pub(crate) fn turn(home: &Path, name: &str) -> R<File> {
    let lock = File::create(home.join(name).with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}
/// Writes something only you can read. It's either all there or not there at all.
pub(crate) fn secret(at: &Path, what: &[u8]) -> R<()> {
    durable::replace(at, what, sync)
}
/// Empties a list of ways in, and says whether there were any. After theft they must all stop working, so a damaged list is
/// moved aside under another name.
pub(crate) fn end_all(home: &Path, name: &str, rows: impl Fn(&Path) -> R<Vec<serde_json::Value>>) -> R<bool> {
    let _turn = turn(home, name)?;
    let at = home.join(name);
    match rows(home) {
        Ok(all) if all.is_empty() => Ok(false),
        Ok(_) => secret(&at, b"[]").map(|()| true),
        Err(e) => {
            if !fs::symlink_metadata(&at)?.is_file() {
                return Err(e);
            }
            fs::rename(&at, free_name(home, &name.replace(".json", "-damaged.json")))?;
            Ok(true)
        }
    }
}
mod durable;
pub(crate) use durable::{sync, unsupported};
pub(crate) fn free(dir: &Path) -> R<u64> {
    let v = rustix::fs::statvfs(dir)?;
    Ok(v.f_bavail.saturating_mul(v.f_frsize))
}
/// Ask the disk itself, not the copy the computer keeps in memory. Otherwise a check could miss real damage.
pub(crate) fn past_the_cache(f: &File) {
    #[cfg(target_vendor = "apple")]
    let _ = rustix::fs::fcntl_nocache(f, true);
    #[cfg(target_os = "linux")]
    let _ = rustix::fs::fadvise(f, 0, None, rustix::fs::Advice::DontNeed);
    #[cfg(not(any(target_vendor = "apple", target_os = "linux")))]
    let _ = f;
}
/// A spinning disk has one arm, so several readers make it slower. Linux says which kind it is.
#[cfg(target_os = "linux")]
pub(crate) fn spins(root: &Path) -> bool {
    use std::os::linux::fs::MetadataExt;
    let Ok(m) = fs::metadata(root) else { return false };
    let disk = format!("/sys/dev/block/{}:{}", rustix::fs::major(m.st_dev()), rustix::fs::minor(m.st_dev()));
    let says = |queue| fs::read_to_string(format!("{disk}/{queue}/rotational")).is_ok_and(|s| s.trim() == "1");
    says("queue") || says("../queue")
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn spins(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_an_old_one_is_set_aside() {
        let home = std::env::temp_dir().join(format!("ferry-key-{}", std::process::id()));
        let first = key(&home).unwrap().public();
        assert_eq!(key(&home).unwrap().public(), first);
        for old in [32, 64] {
            fs::write(home.join("key"), vec![7; old]).unwrap();
            assert_ne!(key(&home).unwrap().public(), first);
        }
        for (at, old) in [("key-old", 32), ("key-old-2", 64)] {
            assert!(fs::read(home.join(at)).unwrap().starts_with(&vec![7; old]), "nothing is thrown away");
        }
        fs::write(home.join("key"), [7; 63]).unwrap();
        assert!(key(&home).is_err(), "a damaged one is never replaced behind your back");
        fs::remove_dir_all(home).unwrap();
    }
}

#[cfg(test)]
mod lists;
