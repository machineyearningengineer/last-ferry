//! Everything we ask the computer itself for: bytes in a file, a new key, and how much room is left.
use crate::R;
use ferry_core::{SecretKey, archive::Source};
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::{FileExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// An open file that the core can read from.
pub(crate) struct Bytes<'a>(pub(crate) &'a File, pub(crate) u64);
impl Source for Bytes<'_> {
    fn size(&self) -> u64 {
        self.1
    }
    fn read(&self, start: u64, count: u64) -> Option<Vec<u8>> {
        let mut b = vec![0; usize::try_from(count).ok()?];
        self.0.read_exact_at(&mut b, start).ok()?;
        Some(b)
    }
}

/// Where Ferry keeps its key and index, unless you say otherwise.
pub fn home() -> R<PathBuf> {
    let home = std::env::home_dir().ok_or("I can't find your home folder. Use --data")?;
    Ok(if cfg!(target_os = "macos") {
        home.join("Library/Application Support/ferry")
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from).join("ferry")
    })
}
/// This ferry's own key. Made once, and only you can read the file.
pub(crate) fn key(home: &Path) -> R<SecretKey> {
    let at = home.join("key");
    // The first test versions had half of today's key, which a quantum computer could forge. Nobody should be kept out of
    // their own comics for that, so it's set aside and a whole one is made.
    if fs::metadata(&at).is_ok_and(|m| m.len() == 32) {
        fs::rename(&at, home.join("key-old"))?;
    }
    if !at.exists() {
        fs::create_dir_all(home)?;
        let mut new = [0; 64];
        getrandom::fill(&mut new).map_err(|_| "couldn't make a key")?;
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&at)?;
        f.write_all(&new)?;
        f.sync_all()?;
    }
    let raw = fs::read(&at)?;
    let ([quantum, today], []) = raw.as_chunks() else { return Err("The key file is damaged".into()) };
    Ok(SecretKey::from_bytes([*quantum, *today]))
}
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
        fs::write(home.join("key"), [7; 32]).unwrap();
        assert_ne!(key(&home).unwrap().public(), first);
        assert_eq!(fs::read(home.join("key-old")).unwrap(), [7; 32], "nothing is thrown away");
        fs::write(home.join("key"), [7; 63]).unwrap();
        assert!(key(&home).is_err(), "a damaged one is never replaced behind your back");
        fs::remove_dir_all(home).unwrap();
    }
}
