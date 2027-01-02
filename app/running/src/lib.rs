//! Which programs are open. What a program calls itself, and how it was started, can be anything. The file it came from
//! can't, and it's still right after that file has moved.
use std::path::PathBuf;

/// Everybody's programs, each by its number and its file. Nothing, if the system won't say. One that's gone, or whose
/// file is, isn't in it.
#[cfg(target_os = "macos")]
pub fn running() -> Option<Vec<(u32, PathBuf)>> {
    let all = everybody()?;
    let all: Vec<_> = all.into_iter().filter_map(|who| Some((u32::try_from(who).ok()?, file(who)?))).collect();
    // Whoever asks is open too. A list without them isn't one to go by.
    all.iter().any(|(who, _)| *who == std::process::id()).then_some(all)
}
/// Only a Mac app needs this.
#[cfg(not(target_os = "macos"))]
pub fn running() -> Option<Vec<(u32, PathBuf)>> {
    None
}

#[cfg(target_os = "macos")]
fn everybody() -> Option<Vec<i32>> {
    let mut room = 4096;
    while room <= 1 << 20 {
        let mut all = vec![0i32; room];
        let bytes = i32::try_from(size_of_val(all.as_slice())).ok()?;
        // SAFETY: the system writes no more than `bytes`, which is exactly how long `all` is.
        let found = unsafe { libc::proc_listallpids(all.as_mut_ptr().cast(), bytes) };
        let found = usize::try_from(found).ok().filter(|n| *n > 0)?;
        // A full list may not be all of them.
        if found < room {
            all.truncate(found);
            return Some(all);
        }
        room *= 4;
    }
    None
}
#[cfg(target_os = "macos")]
fn file(who: i32) -> Option<PathBuf> {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let mut path = vec![0u8; usize::try_from(libc::PROC_PIDPATHINFO_MAXSIZE).ok()?];
    let most = u32::try_from(path.len()).ok()?;
    // SAFETY: the system writes no more than `most` bytes, which is exactly how long `path` is.
    let long = unsafe { libc::proc_pidpath(who, path.as_mut_ptr().cast(), most) };
    path.truncate(usize::try_from(long).ok().filter(|n| *n > 0)?);
    Some(OsString::from_vec(path).into())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::{file, running};

    #[test]
    fn this_one_is_in_the_list_under_its_own_file() {
        let me = std::env::current_exe().and_then(|me| me.canonicalize()).ok();
        let all = running().unwrap_or_default();
        assert!(all.iter().any(|(who, path)| *who == std::process::id() && Some(path) == me.as_ref()));
        // The first program of all belongs to somebody else, and is there too.
        assert!(all.iter().any(|(who, _)| *who == 1));
        assert_eq!(file(i32::MAX), None);
    }
}
