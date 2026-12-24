//! Notices what you add, change or take out while Ferry is sharing, so nobody has to start it again.
//!
//! It asks the folder instead of waiting to be told, because a network drive never tells.
use crate::{
    scan::{self, Changes, Look},
    shelf::Shelf,
    sign,
};
use std::{
    collections::HashSet,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

const OFTEN: Duration = Duration::from_secs(5);
/// Looking may take a hundredth of the time, however big the folder is or slow the disk.
const SHARE: u32 = 100;

/// Looks for as long as it's `open`.
pub(crate) fn keep(shelf: &Shelf, home: &Path, open: &dyn Fn() -> bool) {
    let (mut wait, mut last, mut said) = (OFTEN, Changes::new(), String::new());
    loop {
        sleep(wait);
        if !open() {
            return;
        }
        let start = Instant::now();
        let seen = catch_unwind(AssertUnwindSafe(|| scan::changes(shelf)));
        wait = (start.elapsed() * SHARE).max(OFTEN);
        let done = seen.unwrap_or_else(|_| Err("couldn't look at the folder".into())).and_then(|now| {
            let ready = settled(&last, &now);
            last = now;
            if !ready.is_empty() {
                scan::scan_only(shelf, Look::New, None, Some(&ready))?;
            }
            sign::refresh(shelf, home) // somebody may have copied something into it too
        });
        // A drive that's unplugged is worth saying once, not every five seconds.
        let why = done.err().map_or(String::new(), |e: Box<dyn std::error::Error + Send + Sync>| e.to_string());
        if why != said && !why.is_empty() {
            eprintln!("ferry: {why}");
        }
        said = why;
    }
}

/// What's finished changing. A folder that's still being filled waits until two looks in a row see the same, so half a
/// chapter is never signed as a whole one.
fn settled(last: &Changes, now: &Changes) -> Changes {
    let moved = |a: &Changes, b: &Changes| -> HashSet<_> {
        a.iter()
            .filter(|(at, is)| b.get(*at) != Some(*is))
            .filter_map(|(at, _)| Some(at.parent()?.to_path_buf()))
            .collect()
    };
    let (new, old) = (moved(now, last), moved(last, now));
    let still = |at: &Path| at.parent().is_none_or(|dir| !new.contains(dir) && !old.contains(dir));
    now.iter().filter(|(at, _)| still(at)).map(|(at, is)| (at.clone(), *is)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::Stamp;
    use proptest::{collection::hash_map, option, prelude::*};
    use std::path::PathBuf;

    fn some() -> impl Strategy<Value = Changes> {
        let stamp = option::of((0..3i64).prop_map(|size| Stamp { size, changed: 1, touched: 1, inode: 1 }));
        hash_map((0..3u8, 0..3u8).prop_map(|(dir, name)| PathBuf::from(format!("/{dir}/{name}"))), stamp, 0..9)
    }
    proptest! {
        /// Whatever happens between two looks, a folder is taken whole and only if nothing in it moved.
        #[test]
        fn half_a_folder_is_never_taken(last in some(), now in some()) {
            let ready = settled(&last, &now);
            for dir in ["/0", "/1", "/2"] {
                let of = |all: &Changes| all.iter().filter(|(at, _)| at.starts_with(dir)).map(|(at, is)| (at.clone(), *is)).collect::<Changes>();
                let want = if of(&last) == of(&now) { of(&now) } else { Changes::new() };
                prop_assert_eq!(of(&ready), want);
            }
        }
    }
}
