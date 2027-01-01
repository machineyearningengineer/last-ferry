//! What the helper does once the app has closed: changes the two over, opens the new one, and watches it start.
use crate::{
    R,
    place::{Place, whole},
};
use ferry_renewal::{Journal, Phase, Step};
use std::{
    ffi::OsString,
    fs,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

/// How to open the app, and how patient to be.
#[derive(Clone, Debug)]
pub struct Opening {
    /// The program inside the app, such as `Contents/MacOS/Ferry`.
    pub program: PathBuf,
    /// What it's told. The same as the one that closed was.
    pub args: Vec<OsString>,
    /// How long it may take to show a window.
    pub patience: Duration,
    /// How long it has to stay open after that.
    pub settle: Duration,
}
/// How one start went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    Works,
    /// Somebody quit it, or turned the Mac off, before it was ready. That says nothing about the app.
    Left,
    Fails,
}

impl Place {
    /// Carries an update on from wherever it was, until an app that starts is open. `step` hears what's about to happen.
    /// Nothing else may be open in this place, and nobody else may be doing the same.
    pub fn keep(&self, opening: &Opening, step: &mut dyn FnMut(&str)) -> R<()> {
        let Some(mut journal) = self.read() else { return self.open(opening).map(drop) };
        loop {
            let [at, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
            let next = journal.next(at.as_deref(), beside.as_deref());
            step(&format!("{next:?}"));
            match next {
                // Everything was checked when it arrived. It has been lying there since.
                Step::Begin if !whole(&self.beside()) => break,
                // Until now nothing has moved, so a full disk only means no update today.
                Step::Begin => {
                    journal.took(next);
                    if self.write(&journal).is_err() {
                        break;
                    }
                }
                Step::Exchange => {
                    if self.exchange().is_err() {
                        break;
                    }
                    step("Exchanged");
                    journal.took(next);
                    // If this can't be written, what's where says the same.
                    drop(self.write(&journal));
                }
                Step::Try => {
                    journal.took(next);
                    drop(self.write(&journal));
                    step("Opening");
                    match self.watch(opening) {
                        Start::Works => {
                            self.settle();
                            journal.started();
                        }
                        Start::Left => journal.tries = journal.tries.saturating_sub(1),
                        Start::Fails => continue,
                    }
                    return self.write(&journal);
                }
                // Written first, so a version that doesn't start isn't offered again even if this is where the power goes.
                Step::GoBack => {
                    self.give_up();
                    journal.took(next);
                    drop(self.write(&journal));
                }
                Step::Returned => {
                    journal.took(next);
                    drop(self.write(&journal));
                }
                Step::Rest | Step::Forget => break,
            }
        }
        let mut app = self.open(opening)?;
        // If the old one couldn't come back, this is the one that fails. It mustn't ask for a helper again while this one
        // is still here, or the two would take turns for ever.
        let until = Instant::now() + opening.patience;
        let asks = |j: Journal| matches!(j.phase, Phase::Trying | Phase::Returning);
        while self.read().is_some_and(asks) && Instant::now() < until && matches!(app.try_wait(), Ok(None)) {
            if self.said("begun", app.id()) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
    /// Opens whatever is in place. The app gets everything this program was given, such as where home is, and a group of
    /// its own.
    fn open(&self, opening: &Opening) -> R<Child> {
        let mut app = Command::new(self.app.join(&opening.program));
        app.args(&opening.args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        Ok(app.spawn()?)
    }
    fn watch(&self, opening: &Opening) -> Start {
        let Ok(mut app) = self.open(opening) else { return Start::Fails };
        let started = self.follow(&mut app, opening);
        for word in ["begun", "started"] {
            drop(fs::remove_file(self.note(word, app.id())));
        }
        started
    }
    fn follow(&self, app: &mut Child, opening: &Opening) -> Start {
        let (id, mut until, mut ready) = (app.id(), Instant::now() + opening.patience, false);
        loop {
            if let Ok(Some(how)) = app.try_wait() {
                return left(how, self.said("begun", id), ready || self.said("started", id));
            }
            if !ready && self.said("started", id) {
                (ready, until) = (true, Instant::now() + opening.settle);
            }
            if Instant::now() >= until {
                if ready {
                    return Start::Works;
                }
                // It's the one this opened, and it isn't answering.
                drop(app.kill());
                drop(app.wait());
                return Start::Fails;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    /// The app that's being tried says how far it got. Without a helper to hear it, the app finishes the story itself.
    pub fn say(&self, word: &str) -> R<()> {
        Ok(fs::write(self.note(word, std::process::id()), "")?)
    }
    /// Only what this very program said counts. Somebody may have opened another.
    fn said(&self, word: &str, who: u32) -> bool {
        self.note(word, who).exists()
    }
}
fn left(how: ExitStatus, begun: bool, ready: bool) -> Start {
    // The system's way of asking a program to stop: closing its terminal, ⌃C and turning off.
    let asked = matches!(how.signal(), Some(1 | 2 | 15));
    match (asked || how.success(), begun, ready) {
        (true, _, true) => Start::Works,
        (true, true, false) => Start::Left,
        (false, ..) | (true, false, false) => Start::Fails,
    }
}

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
        if matches!(journal.phase, Phase::Good | Phase::Returned) {
            return Ok(Found::Fine);
        }
        let Some(_held) = self.lock(Duration::ZERO) else {
            self.say("begun")?;
            return Ok(Found::Fine);
        };
        let [at, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
        let next = journal.next(at.as_deref(), beside.as_deref());
        match next {
            Step::GoBack => return Ok(Found::Leave),
            // Whatever was about to move hasn't. If that's back to the old one, the helper has to do it.
            Step::Exchange if journal.phase == Phase::Returning => return Ok(Found::Leave),
            Step::Exchange => journal.phase = Phase::Staged,
            Step::Try | Step::Returned => journal.took(next),
            // Somebody put another app here themselves. If its signature can't be read right now, that's for next time.
            Step::Forget if at.is_some() => journal.took(next),
            Step::Begin | Step::Rest | Step::Forget => return Ok(Found::Fine),
        }
        self.write(&journal)?;
        Ok(Found::Fine)
    }
    /// Said by the app once its window is there.
    pub fn ready(&self) -> R<()> {
        let Some(mut journal) = self.read().filter(|j| matches!(j.phase, Phase::Swapping | Phase::Trying)) else {
            return Ok(());
        };
        let Some(_held) = self.lock(Duration::ZERO) else { return self.say("started") };
        self.settle();
        journal.started();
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
