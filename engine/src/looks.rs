//! Looks through an app's folder while somebody's already reading, so nobody waits for it.
//!
//! One look at a time. Whoever asks while one is running gets another after it, because what they just added may be
//! somewhere it has already been.
use crate::R;
use serde_json::{Value, json};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
};

#[derive(Default)]
struct How {
    on: bool,
    again: bool,
    /// Actions due now, after this look, and after the repeat already requested.
    actions: [usize; 3],
    /// How many times somebody asked.
    asked: u64,
    /// How many have ended.
    done: u64,
    /// How many of those found something.
    found: u64,
    /// Why the last one couldn't finish.
    why: Option<String>,
}
#[derive(Default)]
pub(crate) struct Looks {
    how: Mutex<How>,
    over: Condvar,
}
/// Later looks stay queued until every action due now has finished.
#[must_use]
pub(crate) struct Turn<'a>(&'a Looks);
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut how = self.0.how();
        how.actions[0] -= 1;
        if how.actions[0] == 0 {
            self.0.over.notify_all();
        }
    }
}

impl Looks {
    fn how(&self) -> MutexGuard<'_, How> {
        self.how.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Has `look` run soon, on a thread of its own. It says whether it found anything.
    pub(crate) fn ask(self: &Arc<Self>, look: impl FnMut() -> R<bool> + Send + 'static) -> R<()> {
        let mut how = self.how();
        how.asked += 1;
        if how.on {
            how.again = true;
            return Ok(());
        }
        let all = self.clone();
        thread::Builder::new().name("look".into()).spawn(move || all.run(look))?;
        how.on = true;
        Ok(())
    }
    fn run(&self, mut look: impl FnMut() -> R<bool>) {
        loop {
            drop(self.over.wait_while(self.how(), |how| how.actions[0] > 0).unwrap_or_else(PoisonError::into_inner));
            let said = catch_unwind(AssertUnwindSafe(&mut look));
            let said = said
                .unwrap_or_else(|_| Err("Ferry crashed while it looked. Nothing in your folder was changed".into()));
            let mut how = self.how();
            how.done += 1;
            how.found += u64::from(matches!(said, Ok(true)));
            how.why = said.err().map(|e| e.to_string());
            how.on = std::mem::take(&mut how.again);
            how.actions.rotate_left(1);
            self.over.notify_all();
            if !how.on {
                return;
            }
        }
    }
    /// Whether one is running.
    pub(crate) fn on(&self) -> bool {
        self.how().on
    }
    /// Reserve a place before releasing the mutex. A later request can't extend this wait.
    pub(crate) fn turn(&self) -> Turn<'_> {
        let mut how = self.how();
        let ahead = usize::from(how.on) + usize::from(how.again);
        how.actions[ahead] += 1;
        let until = how.done + ahead as u64;
        drop(self.over.wait_while(how, |how| how.done < until).unwrap_or_else(PoisonError::into_inner));
        Turn(self)
    }
    #[cfg(test)]
    pub(crate) fn wait(&self) {
        drop(self.turn());
    }
    /// For the app, which asks now and then while one is running.
    pub(crate) fn said(&self) -> Value {
        let how = self.how();
        json!({ "on": how.on, "asked": how.asked, "done": how.done, "found": how.found, "why": how.why })
    }
}

#[cfg(test)]
mod tests;
