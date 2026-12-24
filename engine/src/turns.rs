//! Pages go out a couple at a time, and everybody else waits a moment. Sending thirty at once takes just as long, but then
//! nobody has a whole page to pass on until the very end. core/laws/spread.rs measures the difference.
use std::{
    net::IpAddr,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How many go out at once.
const AT_ONCE: usize = 2;
/// Somebody slow keeps going after this, but no longer holds up the next one.
const LONG: Duration = Duration::from_secs(5);

#[derive(Default)]
struct State {
    /// Who's being sent something, and since when.
    on: Vec<(u64, IpAddr, Instant)>,
    waiting: Vec<(u64, IpAddr)>,
    last: u64,
}
impl State {
    fn started_lately(&self) -> impl Iterator<Item = Duration> {
        self.on.iter().filter_map(|(_, _, at)| LONG.checked_sub(at.elapsed())).filter(|left| !left.is_zero())
    }
    /// Whoever is being sent the least goes first, so asking many times doesn't help.
    fn next(&self) -> Option<u64> {
        let sent = |who: &IpAddr| self.on.iter().filter(|(_, w, _)| w == who).count();
        self.waiting.iter().min_by_key(|(id, who)| (sent(who), *id)).map(|(id, _)| *id)
    }
}
#[derive(Default)]
pub(crate) struct Turns {
    state: Mutex<State>,
    moved: Condvar,
}
/// Somebody's turn. It ends when this is dropped.
pub(crate) struct Turn<'a>(&'a Turns, u64);
impl Turns {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Waits until it's their turn.
    pub(crate) fn wait(&self, who: IpAddr) -> Turn<'_> {
        let mut state = self.state();
        state.last += 1;
        let me = state.last;
        state.waiting.push((me, who));
        loop {
            let soonest = state.started_lately().min();
            if state.started_lately().count() < AT_ONCE {
                if state.next() == Some(me) {
                    state.waiting.retain(|(id, _)| *id != me);
                    state.on.push((me, who, Instant::now()));
                    drop(state);
                    self.moved.notify_all();
                    return Turn(self, me);
                }
                state = self.moved.wait(state).unwrap_or_else(PoisonError::into_inner);
            } else {
                let left = soonest.unwrap_or(LONG);
                state = self.moved.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
            }
        }
    }
}
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.state().on.retain(|(id, _, _)| *id != self.1);
        self.0.moved.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread};

    #[test]
    fn two_at_once_and_whoever_has_least_goes_next() {
        let (all, who) = (Turns::default(), |n: u8| IpAddr::from([10, 0, 0, n]));
        let (one, two) = (all.wait(who(1)), all.wait(who(1)));
        let (said, heard) = mpsc::channel();
        thread::scope(|s| {
            for (order, n) in [1, 1, 2].into_iter().enumerate() {
                let (all, said) = (&all, said.clone());
                s.spawn(move || {
                    let turn = all.wait(who(n));
                    said.send((order, n)).unwrap();
                    thread::sleep(Duration::from_millis(30));
                    drop(turn);
                });
                while all.state().waiting.len() <= order {
                    thread::yield_now();
                }
            }
            assert!(heard.recv_timeout(Duration::from_millis(50)).is_err(), "nobody goes while two are going");
            drop(one);
            assert_eq!(heard.recv().unwrap(), (2, 2), "the one who has nothing yet goes first");
            assert_eq!(heard.recv().unwrap(), (0, 1));
            assert_eq!(heard.recv().unwrap(), (1, 1));
        });
        drop(two);
        assert!(all.state().on.is_empty() && all.state().waiting.is_empty());
    }
    #[test]
    fn somebody_slow_doesnt_hold_everybody_up() {
        let (all, who) = (Turns::default(), IpAddr::from([10, 0, 0, 1]));
        let _slow = (all.wait(who), all.wait(who));
        let before = Instant::now();
        let ago = before.checked_sub(LONG - Duration::from_millis(80)).unwrap();
        all.state().on.iter_mut().for_each(|x| x.2 = ago);
        drop(all.wait(who));
        assert!((60..2000).contains(&before.elapsed().as_millis()));
    }
}
