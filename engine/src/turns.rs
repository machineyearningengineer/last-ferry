//! Pages go out a few at a time, and everybody else waits a moment. The core says who goes and how many. This is only the
//! clock, and the threads that wait.
use ferry_core::turns::{Next, Turns as Order};
use std::{
    net::IpAddr,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

struct State {
    order: Order<IpAddr>,
    /// One of those waiting looks again at this time. The others sleep until somebody's told to go.
    again: u64,
    awake: bool,
}
pub(crate) struct Turns {
    state: Mutex<State>,
    moved: Condvar,
    began: Instant,
}
impl Default for Turns {
    fn default() -> Turns {
        let state = Mutex::new(State { order: Order::default(), again: 0, awake: false });
        Turns { state, moved: Condvar::new(), began: Instant::now() }
    }
}
/// Somebody's turn. It ends when this is dropped.
pub(crate) struct Turn<'a> {
    all: &'a Turns,
    id: u64,
    /// How much of it has gone.
    sent: u64,
}
impl Turns {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }
    /// Waits until it's their turn to be sent this many bytes.
    pub(crate) fn wait(&self, who: IpAddr, size: u64) -> Turn<'_> {
        let mut state = self.state();
        let turn = Turn { all: self, id: state.order.ask(who, size), sent: 0 };
        self.until(state, turn.id);
        turn
    }
    /// Tells everybody whose turn it is now.
    fn go(&self, state: &mut State) {
        loop {
            match state.order.next(self.now()) {
                Next::Go(_) => self.moved.notify_all(),
                Next::Later(at) => return state.again = at,
                Next::Nobody => return,
            }
        }
    }
    fn until(&self, mut state: MutexGuard<'_, State>, id: u64) {
        self.go(&mut state);
        while !state.order.goes(id) {
            if state.awake {
                state = self.moved.wait(state).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            state.awake = true;
            let left = Duration::from_millis(state.again.saturating_sub(self.now()).max(1));
            state = self.moved.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
            state.awake = false;
            self.go(&mut state);
        }
        // Somebody else has to look again now, if this was the one who did.
        if !state.awake {
            self.moved.notify_one();
        }
    }
}
impl Turn<'_> {
    /// This much more has gone. If it's somebody else's turn now, this waits for the next one.
    pub(crate) fn sent(&mut self, n: u64) {
        self.sent += n;
        let mut state = self.all.state();
        if !state.order.sent(self.id, self.sent, self.all.now()) {
            self.all.until(state, self.id);
        }
    }
}
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut state = self.all.state();
        state.order.done(self.id);
        self.all.go(&mut state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread};

    fn who(n: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, n])
    }
    /// Eight people on slow lines want four pages each, and nobody else is slow. Once that shows, more than two go at once.
    /// If a thread were ever left asleep, this wouldn't end.
    #[test]
    fn more_go_when_it_isnt_our_line_that_is_slow() {
        let (all, on, most) = (Turns::default(), Mutex::new(0), Mutex::new(0));
        let (said, heard) = mpsc::channel();
        thread::scope(|s| {
            for n in 0..32 {
                let (all, on, most, said) = (&all, &on, &most, said.clone());
                s.spawn(move || {
                    let mut left = 640 << 10;
                    let mut turn = all.wait(who(n % 8), left);
                    while left > 0 {
                        *on.lock().unwrap() += 1;
                        let start = Instant::now();
                        thread::sleep(Duration::from_millis(20));
                        let now = *on.lock().unwrap();
                        let mut most = most.lock().unwrap();
                        *most = now.max(*most);
                        drop(most);
                        *on.lock().unwrap() -= 1;
                        // The line carries 32 KiB per 20 ms even when the OS wakes this thread late.
                        // Count only time spent sending, since sent() can wait for another turn.
                        let bytes = left.min((start.elapsed().as_micros() * (32 << 10) / 20_000) as u64);
                        left -= bytes;
                        turn.sent(bytes);
                    }
                    drop(turn);
                    said.send(()).unwrap();
                });
            }
            for _ in 0..32 {
                heard.recv_timeout(Duration::from_secs(30)).unwrap();
            }
        });
        assert!(*most.lock().unwrap() > 2, "only {} at once", most.lock().unwrap());
        assert!(!all.state().awake);
    }
    #[test]
    fn somebody_who_takes_nothing_doesnt_hold_everybody_up() {
        let all = Turns::default();
        let _still = (all.wait(who(1), 1000), all.wait(who(1), 1000));
        let before = Instant::now();
        drop(all.wait(who(2), 1000));
        assert!((900..4000).contains(&before.elapsed().as_millis()));
    }
}
