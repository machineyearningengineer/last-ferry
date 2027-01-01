//! How much of other people's pages is unpacked at once. Each page has a limit of its own, and several hands read at the
//! same time, so without this eight enormous ones would fill a phone.
use crate::R;
use ferry_core::archive::Entry;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The most one comic may unpack to. Pictures hardly squeeze, so the longest archive this can read, 4 GB, isn't much more.
const WHOLE: u64 = 8 << 30;
/// Whether unpacking all of these would ever be done. Each can be small enough by itself, and thousands of them never end.
pub(crate) fn ends(inside: &[Entry]) -> R<()> {
    let all = inside.iter().fold(0u64, |sum, e| sum.saturating_add(e.size));
    if all > WHOLE { Err("it unpacks to far more than a comic holds".into()) } else { Ok(()) }
}
/// How much memory it takes to read this one.
pub(crate) fn holds(e: &Entry) -> u64 {
    e.packed.saturating_add(if e.squeezed { e.size } else { 0 })
}

/// Some bytes that are shared out. Ordinary pages all fit, and enormous ones wait for each other.
pub(crate) struct Memory {
    most: u64,
    /// Whoever's first in line. Nobody small goes past somebody big who's waiting, or that one might wait for ever.
    first: Mutex<()>,
    left: Mutex<u64>,
    moved: Condvar,
}
/// A share of it, given back when this is dropped. Nobody may ask for a second while they have one.
pub(crate) struct Held<'a>(&'a Memory, u64);
impl Memory {
    pub(crate) const fn new(most: u64) -> Memory {
        Memory { most, first: Mutex::new(()), left: Mutex::new(most), moved: Condvar::new() }
    }
    /// Waits until there's this much left. Asking for more than there ever is means all of it.
    pub(crate) fn hold(&self, want: u64) -> Held<'_> {
        let want = want.min(self.most);
        let _first = lock(&self.first);
        let mut left = lock(&self.left);
        while *left < want {
            left = self.moved.wait(left).unwrap_or_else(PoisonError::into_inner);
        }
        *left -= want;
        Held(self, want)
    }
}
impl Drop for Held<'_> {
    fn drop(&mut self) {
        *lock(&self.0.left) += self.1;
        self.0.moved.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::archive::PAGE;
    use std::{thread, time::Duration};

    #[test]
    fn a_comic_that_unpacks_for_ever_is_refused() {
        let page = |size| Entry { name: String::new(), start: 0, packed: 1, size, squeezed: true, crc: 0 };
        let mut pages = vec![page(PAGE); usize::try_from(WHOLE / PAGE).unwrap()];
        assert!(ends(&pages).is_ok());
        pages.push(page(1));
        assert!(ends(&pages).is_err());
        pages[0].size = u64::MAX;
        assert!(ends(&pages).is_err());
    }

    #[test]
    fn never_more_at_once_than_there_is_and_everybody_gets_a_turn() {
        let (all, now) = (Memory::new(100), Mutex::new((0u64, 0u64)));
        thread::scope(|s| {
            for n in 0..8u64 {
                let (all, now) = (&all, &now);
                s.spawn(move || {
                    for turn in 0..20 {
                        // One of them always wants more than there is.
                        let want = if n == 0 { 500 } else { (n * 13 + turn) % 60 };
                        let held = all.hold(want);
                        let mut it = now.lock().unwrap();
                        it.0 += held.1;
                        it.1 = it.1.max(it.0);
                        drop(it);
                        thread::sleep(Duration::from_micros(200));
                        now.lock().unwrap().0 -= held.1;
                    }
                });
            }
        });
        assert_eq!((now.lock().unwrap().0, *all.left.lock().unwrap()), (0, 100));
        assert!(now.lock().unwrap().1 <= 100);
    }
}
