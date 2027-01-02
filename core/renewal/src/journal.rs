//! What's written down while one app takes another's place. Whoever finds it, after a crash or a power cut, works out the
//! same next step from it and from which app is where.
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// How often a new version may fail to start before the old one comes back.
pub const MOST_TRIES: u8 = 2;
/// How many versions that didn't start are remembered.
const MOST_FAILED: usize = 16;
const MOST_BYTES: usize = 64 << 10;

/// How far it got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The new one is checked and waiting beside the old one.
    Staged,
    /// They're about to change places.
    Swapping,
    /// The new one is in place and hasn't shown that it starts.
    Trying,
    /// It started.
    Good,
    /// It didn't, and they're about to change back.
    Returning,
    /// The old one is back.
    Returned,
}
/// What to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Get ready to change places.
    Begin,
    /// Change places.
    Exchange,
    /// Open the new one and see.
    Try,
    /// Stop trying. This is written down before anything moves.
    GoBack,
    /// The old one is back. Say so.
    Returned,
    /// It's over.
    Rest,
    /// Something else is there now. Leave it alone.
    Forget,
}

/// The whole story of one update. Apps are told apart by what their signature covers, which no two builds share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    v: u8,
    /// The old app, and its version.
    pub from: [String; 2],
    /// The new one.
    pub to: [String; 2],
    /// How far it got.
    pub phase: Phase,
    /// How often the new one has been opened without showing that it starts.
    pub tries: u8,
    /// Whether the person has heard how it ended.
    pub told: bool,
    /// Versions that didn't start here.
    pub failed: Vec<String>,
}
impl Journal {
    /// The new one is beside the old one.
    pub fn new(from: [&str; 2], to: [&str; 2], failed: Vec<String>) -> Journal {
        let own = |two: [&str; 2]| two.map(String::from);
        Journal { v: 1, from: own(from), to: own(to), phase: Phase::Staged, tries: 0, told: false, failed }
    }
    /// What to do, given which app is in place and which is beside it.
    pub fn next(&self, at: Option<&str>, beside: Option<&str>) -> Step {
        let ([old, _], [new, _]) = (&self.from, &self.to);
        let (old, new) = (Some(old.as_str()), Some(new.as_str()));
        let (before, after) = (at == old && beside == new, at == new && beside == old);
        match self.phase {
            Phase::Good | Phase::Returned => Step::Rest,
            Phase::Staged if before => Step::Begin,
            Phase::Swapping if before => Step::Exchange,
            Phase::Swapping | Phase::Trying if after && self.tries < MOST_TRIES => Step::Try,
            Phase::Swapping | Phase::Trying if after => Step::GoBack,
            Phase::Returning if after => Step::Exchange,
            Phase::Trying | Phase::Returning if before => Step::Returned,
            _ => Step::Forget,
        }
    }
    /// What to write down. Everything but `Exchange` is written before it's done.
    pub fn took(&mut self, step: Step) {
        match step {
            Step::Begin => self.phase = Phase::Swapping,
            Step::Exchange if self.phase == Phase::Swapping => self.phase = Phase::Trying,
            Step::Try => (self.phase, self.tries) = (Phase::Trying, self.tries.saturating_add(1)),
            Step::GoBack => {
                self.phase = Phase::Returning;
                self.fail();
            }
            Step::Exchange | Step::Returned => {
                self.phase = Phase::Returned;
                self.fail();
            }
            // Whoever put something else there knows more than this does.
            Step::Forget => (self.phase, self.told) = (Phase::Returned, true),
            Step::Rest => {}
        }
    }
    /// The new one showed that it starts.
    pub fn started(&mut self) {
        self.phase = Phase::Good;
    }
    /// Somebody quit it before it could show anything, so that time doesn't count.
    pub fn quit(&mut self) {
        if self.phase == Phase::Trying {
            self.tries = self.tries.saturating_sub(1);
        }
    }
    fn fail(&mut self) {
        let [_, version] = &self.to;
        if !self.failed.contains(version) {
            self.failed.push(version.clone());
        }
        self.failed.drain(..self.failed.len().saturating_sub(MOST_FAILED));
    }
    /// The version that didn't start, if nobody has been told.
    pub fn news(&self) -> Option<&str> {
        let [_, version] = &self.to;
        (self.phase == Phase::Returned && !self.told).then_some(version)
    }
    /// What a file says, if this version understands it.
    pub fn read(raw: &[u8]) -> Option<Journal> {
        let small = raw.len() <= MOST_BYTES;
        small.then(|| serde_json::from_slice(raw).ok()).flatten().filter(|j: &Journal| j.v == 1)
    }
    /// The file.
    pub fn write(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }
}
