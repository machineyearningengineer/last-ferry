//! What the app itself says while it opens and closes. A helper may be watching, or there may be none.
use crate::{
    R,
    line::{Word, say},
    place::Place,
    seal::Look,
};
use ferry_renewal::{Journal, Phase, Step};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// Whether this start was counted as a try, and hasn't shown yet that it works.
static COUNTED: AtomicBool = AtomicBool::new(false);

/// What the app found when it opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Carry on.
    Fine,
    /// This version keeps failing. Close at once, and the helper puts the old one back.
    Leave,
}
impl Place {
    /// Said by the app as soon as it runs. If a helper is watching, it only has to hear that. If not, because the power
    /// went, this start counts as a try of its own.
    pub fn begin(&self) -> R<Found> {
        let Some(mut journal) = self.read() else { return Ok(Found::Fine) };
        // A helper that's watching lets go as soon as it hears this one, so whether there is one has to be known first.
        let held = self.lock(Duration::ZERO);
        let watched = say(Word::Begun);
        // Somebody opened this one while a helper waits to put the old one back. One that a helper opened stays, or the
        // two would take turns for ever.
        if held.is_none() && !watched && self.returning() && self.may_come_back(&journal, Look::Program).is_some() {
            return Ok(Found::Leave);
        }
        if held.is_none() || matches!(journal.phase, Phase::Good | Phase::Returned) {
            return Ok(Found::Fine);
        }
        let [at, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
        let next = journal.next(at.as_deref(), beside.as_deref());
        match next {
            // The helper has to do it. But never for an app that isn't the one this was an update of.
            Step::GoBack | Step::Exchange if next == Step::GoBack || journal.phase == Phase::Returning => {
                if self.may_come_back(&journal, Look::Program).is_some() {
                    return Ok(Found::Leave);
                }
                journal.took(Step::Forget);
            }
            // Whatever was about to move hasn't.
            Step::Exchange => journal.phase = Phase::Staged,
            Step::Try | Step::Returned => journal.took(next),
            // Somebody put another app here themselves. If its signature can't be read right now, that's for next time.
            Step::Forget if at.is_some() => journal.took(next),
            Step::Begin | Step::GoBack | Step::Rest | Step::Forget => return Ok(Found::Fine),
        }
        self.write(&journal)?;
        COUNTED.store(next == Step::Try, Ordering::SeqCst);
        Ok(Found::Fine)
    }
    /// Said by the app once its window is there.
    pub fn ready(&self) -> R<()> {
        let Some(mut journal) = self.read() else { return Ok(()) };
        say(Word::Ready);
        if !matches!(journal.phase, Phase::Swapping | Phase::Trying) {
            return Ok(());
        }
        // A helper that's watching decides that itself.
        let Some(_held) = self.lock(Duration::ZERO) else { return Ok(()) };
        self.settle();
        journal.started();
        self.write(&journal)?;
        // Not before it's written down. Quitting in between would leave a start that nobody took back.
        COUNTED.store(false, Ordering::SeqCst);
        Ok(())
    }
    /// Said by the app as it closes because you asked it to. If its window wasn't there yet, that start says nothing about it.
    pub fn quit(&self) -> R<()> {
        if !COUNTED.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let Some(_held) = self.lock(Duration::from_secs(1)) else { return Ok(()) };
        let Some(mut journal) = self.read() else { return Ok(()) };
        journal.quit();
        self.write(&journal)
    }
}
/// The journal of an app nobody is trying to update, with the news in it marked as heard.
pub(crate) fn heard(place: &Place) -> R<()> {
    let Some(_held) = place.lock(Duration::from_secs(2)) else { return Ok(()) };
    let Some(mut journal) = place.read().filter(|j: &Journal| j.news().is_some()) else { return Ok(()) };
    journal.told = true;
    place.write(&journal)
}
