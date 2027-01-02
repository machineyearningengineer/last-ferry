//! How much of other people's pages is unpacked at once. Each page has a limit of its own, and several hands read at the
//! same time, so without this eight enormous ones would fill a phone.
use crate::R;
use ferry_core::archive::Entry;
use std::{
    collections::BTreeMap,
    net::IpAddr,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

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

/// What's set aside for guests' enormous pages. A guest can take as long as they like over one, so nobody waits long here,
/// and one address never has much of it. There's no line: a page that fits goes past one that doesn't, and whoever's told
/// we're busy asks again.
pub(crate) struct Guests {
    most: u64,
    /// One address can have one page of any size, or several that come to this.
    each: u64,
    patience: Duration,
    held: Mutex<BTreeMap<IpAddr, u64>>,
    moved: Condvar,
}
/// One guest's share of it, given back when this is dropped.
pub(crate) struct Lent<'a> {
    from: &'a Guests,
    who: IpAddr,
    much: u64,
}
impl Guests {
    pub(crate) const fn new(most: u64, each: u64, patience: Duration) -> Guests {
        Guests { most, each, patience, held: Mutex::new(BTreeMap::new()), moved: Condvar::new() }
    }
    /// Nothing if there's still no room once we've waited.
    pub(crate) fn lend(&self, who: IpAddr, want: u64) -> Option<Lent<'_>> {
        let (much, until) = (want.min(self.most), Instant::now() + self.patience);
        let mut held = lock(&self.held);
        loop {
            let (all, mine) = (held.values().sum::<u64>(), held.get(&who).copied().unwrap_or(0));
            if all + much <= self.most && (mine == 0 || mine + much <= self.each) {
                held.insert(who, mine + much);
                return Some(Lent { from: self, who, much });
            }
            let left = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
            held = self.moved.wait_timeout(held, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}
impl Lent<'_> {
    /// Gives back all but this much.
    pub(crate) fn keep(&mut self, much: u64) {
        let over = self.much.saturating_sub(much);
        self.much -= over;
        let mut held = lock(&self.from.held);
        if let Some(mine) = held.get_mut(&self.who) {
            *mine -= over;
            if *mine == 0 {
                held.remove(&self.who);
            }
        }
        drop(held);
        self.from.moved.notify_all();
    }
}
impl Drop for Lent<'_> {
    fn drop(&mut self) {
        self.keep(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::archive::PAGE;
    use std::thread;

    fn guest(n: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, n])
    }

    #[test]
    fn a_guest_who_cannot_have_room_is_told_soon() {
        let all = Guests::new(100, 30, Duration::from_millis(200));
        let held = all.lend(guest(1), 500);
        let began = Instant::now();
        thread::scope(|s| {
            for n in 2..8 {
                let all = &all;
                s.spawn(move || assert!(all.lend(guest(n), 10).is_none()));
            }
        });
        // All of them together, and not one after another.
        assert!((200..900).contains(&began.elapsed().as_millis()), "{:?}", began.elapsed());
        drop(held);
        assert!(all.lend(guest(2), 100).is_some());
        assert!(lock(&all.held).is_empty());
    }

    #[test]
    fn one_or_two_guests_cannot_take_it_all() {
        let all = Guests::new(4 * PAGE, PAGE, Duration::ZERO);
        let mut held = vec![];
        for n in [1, 2] {
            for _ in 0..20 {
                // The biggest page there is, packed as badly as it can be.
                for size in [PAGE, 30 << 20, 9 << 20] {
                    if let Some(mut one) = all.lend(guest(n), 2 * size) {
                        one.keep(size);
                        held.push(one);
                    }
                }
            }
        }
        assert_eq!(held.len(), 2, "each has one enormous page");
        assert!(all.lend(guest(3), 2 * PAGE).is_some(), "and there's room for anybody else's");
        // Small ones add up as well.
        held.clear();
        while let Some(mut one) = all.lend(guest(1), 18 << 20) {
            one.keep(9 << 20);
            held.push(one);
        }
        assert!(held.iter().map(|one| one.much).sum::<u64>() <= PAGE);
    }

    #[test]
    fn what_is_given_back_goes_to_whoever_waits_and_nobody_holds_up_anybody_else() {
        let all = Guests::new(100, 30, Duration::from_secs(20));
        let mut first = all.lend(guest(1), 80).unwrap();
        let began = Instant::now();
        thread::scope(|s| {
            // Too much for the same guest, and too much for what's left. Neither is in the way of one that fits.
            let same = s.spawn(|| all.lend(guest(1), 15).is_some());
            let big = s.spawn(|| all.lend(guest(2), 70).is_some());
            thread::sleep(Duration::from_millis(100));
            assert!(all.lend(guest(3), 20).is_some());
            assert!(!same.is_finished() && !big.is_finished());
            first.keep(10);
            assert!(same.join().unwrap() && big.join().unwrap());
        });
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    }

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
