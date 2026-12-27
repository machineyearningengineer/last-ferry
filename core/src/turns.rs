//! Send a few pages at a time so readers can pass complete pages on sooner.
//! Briefly admit more readers. If existing transfers slow down, our line is full and we back off.
use alloc::vec::Vec;

/// How many go at once until we know there's room for more.
pub const FEW: usize = 2;
const LOOK: u64 = 100; // Milliseconds between checks.
const SPAN: u64 = 250; // Settle for this long, then time for just as long.
const LONG: u64 = 5000; // Slow transfers keep going but stop holding up the queue.
const STILL: u64 = 1000; // If nobody took a byte, the bottleneck is elsewhere.
// A trial costs the first reader time. Only try when both the page and the line are quick enough.
const QUICK: u64 = 2500; // Expected milliseconds per page.
const LEAST: u64 = 1_250_000; // Bytes per second.
const REST: u64 = 16; // Wait this many times the delay caused by a failed trial.
const DUE: u64 = 4000; // Give interrupted transfers priority after this many milliseconds.

cases! {
    /// What to do now.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Next {
        Go(u64) => "Send this one its page, or the rest of it.",
        Later(u64) => "Nobody yet. Ask again at this time, or as soon as somebody comes or is done.",
        Nobody => "Nobody's waiting.",
    }
}

struct Wait<W> {
    id: u64,
    who: W,
    size: u64,
    sent: u64,
    due: u64,
}
struct Turn<W> {
    id: u64,
    who: W,
    since: u64,
    size: u64,
    from: u64,
    sent: u64,
    moved: u64,
    mark: Option<(u64, u64)>, // What they'd been sent, and when they'd last taken something, when we started to time them.
}
impl<W> Turn<W> {
    /// How quickly they're taking it, once they've been timed for long enough to say. The start isn't timed: our own
    /// computer takes that, and the end of somebody else's page may still be on its way.
    fn time(&mut self, now: u64) -> Option<u64> {
        let Some((sent, at)) = self.mark else {
            self.mark = (now.saturating_sub(self.since) >= SPAN).then_some((self.sent, self.moved));
            return None;
        };
        let enough = self.moved >= at.saturating_add(SPAN);
        enough.then(|| {
            self.mark = Some((self.sent, self.moved));
            pace(self.sent, sent, self.moved, at)
        })
    }
}
fn pace(sent: u64, before: u64, now: u64, then: u64) -> u64 {
    sent.saturating_sub(before).saturating_mul(1000).checked_div(now.saturating_sub(then)).unwrap_or(0)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Timing,                                            // Measure the baseline.
    Trying { since: u64, most: usize, settled: bool }, // Admit more, settle, then time them.
    Resting(u64),                                      // No room. Retry at this time.
}

/// Everybody who's being sent a page, or waiting for one. `W` is their address, because one address has one line.
pub struct Turns<W> {
    on: Vec<Turn<W>>,
    waiting: Vec<Wait<W>>,
    last: u64,
    room: usize,
    step: Step,
    look: u64,
    seen: Vec<u64>, // Bytes per second since the last step.
    usual: u64,     // Median before admitting more.
}
impl<W> Default for Turns<W> {
    fn default() -> Turns<W> {
        let (on, waiting, seen) = (Vec::new(), Vec::new(), Vec::new());
        Turns { on, waiting, last: 0, room: FEW, step: Step::Timing, look: 0, seen, usual: 0 }
    }
}
impl<W: Copy + Eq> Turns<W> {
    /// Somebody wants this many bytes. They're known by the number this gives.
    pub fn ask(&mut self, who: W, size: u64) -> u64 {
        self.last = self.last.saturating_add(1);
        self.waiting.push(Wait { id: self.last, who, size, sent: 0, due: u64::MAX });
        self.last
    }
    /// How much of it they've taken by now. False means it's somebody else's turn, and they wait again for the rest.
    pub fn sent(&mut self, id: u64, sent: u64, now: u64) -> bool {
        if let Some(t) = self.on.iter_mut().find(|t| t.id == id) {
            (t.sent, t.moved) = (sent, now);
            return true;
        }
        self.waiting.iter_mut().filter(|w| w.id == id).for_each(|w| w.sent = sent);
        false
    }
    /// They have all of it, or they've left.
    pub fn done(&mut self, id: u64) {
        let began = if let Step::Trying { since, .. } = self.step { since } else { 0 };
        // A short page is timed whole. If it went in no time, our own computer took it, and they haven't yet.
        let short = |t: &Turn<W>| (SPAN / 10..SPAN * 2).contains(&t.moved.saturating_sub(t.since));
        let whole = |t: &&Turn<W>| t.id == id && t.sent >= t.size && t.from == 0 && t.since >= began && short(t);
        self.seen.extend(self.on.iter().find(whole).map(|t| pace(t.sent, 0, t.moved, t.since)));
        self.on.retain(|t| t.id != id);
        self.waiting.retain(|w| w.id != id);
        if self.on.is_empty() {
            self.room = FEW;
        }
    }
    /// Whether it is their turn.
    pub fn goes(&self, id: u64) -> bool {
        self.on.iter().any(|t| t.id == id)
    }
    /// Whoever is being sent the least goes first, so asking many times doesn't help. Only somebody who has been stopped
    /// halfway for a while goes before that.
    pub fn next(&mut self, now: u64) -> Next {
        if now >= self.look {
            self.look(now);
            self.look = now.saturating_add(LOOK);
        }
        let first = self.waiting.iter().min_by_key(|w| (w.due > now, self.going(w.who), w.id));
        let Some(&Wait { id, who, size, sent, due }) = first else { return Next::Nobody };
        let more = matches!(self.step, Step::Trying { most, .. } if self.on.len() < most && self.going(who) == 0);
        if more || due.saturating_add(DUE) <= now || self.count(now) < self.room {
            self.waiting.retain(|w| w.id != id);
            self.on.push(Turn { id, who, since: now, size, from: sent, sent, moved: now, mark: None });
            return Next::Go(id);
        }
        let long = self.on.iter().map(|t| t.since.saturating_add(LONG)).filter(|at| *at > now);
        Next::Later(long.fold(self.look, u64::min))
    }
    fn going(&self, who: W) -> usize {
        self.on.iter().filter(|t| t.who == who).count()
    }
    /// How many stand in the way of the next one.
    fn count(&self, now: u64) -> usize {
        let still = self.on.iter().all(|t| now.saturating_sub(t.moved) >= STILL);
        if still { 0 } else { self.on.iter().filter(|t| now.saturating_sub(t.since) < LONG).count() }
    }

    fn look(&mut self, now: u64) {
        // A page once expected to be quick is still here. Stop filling the old number of slots.
        if self.room > FEW && self.on.iter().any(|t| now.saturating_sub(t.since) >= QUICK) {
            self.room = FEW;
            self.step(Step::Resting(now.saturating_add(LONG)));
        }
        match self.step {
            Step::Resting(until) if now < until => {}
            // Things change, so what there was room for has to be shown again.
            Step::Resting(_) => {
                self.room = (self.room / 2).max(FEW);
                self.step(Step::Timing);
            }
            Step::Timing => {
                self.seen.extend(self.on.iter_mut().filter_map(|t| t.time(now)));
                self.begin(now);
            }
            Step::Trying { since, .. } if now < since.saturating_add(SPAN) => {}
            Step::Trying { since, most, settled: false } => {
                self.on.iter_mut().for_each(|t| t.mark = Some((t.sent, t.moved)));
                self.step = Step::Trying { since, most, settled: true };
            }
            Step::Trying { since, most, .. } => {
                self.seen.extend(self.on.iter_mut().filter_map(|t| t.time(now)));
                if self.seen.len() >= most.saturating_sub(FEW) || now >= since.saturating_add(SPAN + STILL) {
                    self.judge(now, since);
                }
            }
        }
    }
    fn step(&mut self, step: Step) {
        self.step = step;
        self.seen.clear();
    }
    /// The middle one of what we've seen. Of two in the middle, the one that makes it harder to say there's room.
    fn middle(&mut self, before: bool) -> u64 {
        self.seen.sort_unstable();
        let last = self.seen.len().saturating_sub(usize::from(!before));
        self.seen.get(last / 2).copied().unwrap_or(0)
    }
    /// Lets more go, if at least as many as are going already are waiting for a page that would be quick and aren't being
    /// sent anything, and there's enough to compare with. When most of those going have taken long already, the few more
    /// this lets in wouldn't show.
    fn begin(&mut self, now: u64) {
        let (going, count) = (self.on.len(), self.count(now));
        let usual = self.middle(true).max(self.usual / 2);
        let mut new: Vec<W> = Vec::new();
        for w in &self.waiting {
            let quick = usual >= LEAST && w.size.saturating_mul(1000) / QUICK <= usual;
            if quick && self.going(w.who) == 0 && !new.contains(&w.who) {
                new.push(w.who);
            }
        }
        let enough = going.saturating_add(FEW);
        if self.seen.len() >= enough
            && new.len() >= going
            && going <= count.saturating_mul(2)
            && (FEW..=self.room).contains(&count)
        {
            // What's left of the last try can make this look slow, so what it was before that counts for half.
            self.usual = usual;
            let most = going.saturating_add(count.saturating_mul(3));
            self.step(Step::Trying { since: now, most, settled: false });
        } else if self.seen.len() > enough.saturating_mul(4) {
            self.seen.drain(..enough);
        }
    }
    /// Whether they're still about as quick. If not, whoever was let in goes back to waiting. With twice as many on a full
    /// line it would be half, and with four times as many a quarter.
    fn judge(&mut self, now: u64, since: u64) {
        if self.middle(false).saturating_mul(4) >= self.usual.saturating_mul(3) {
            self.room = self.room.max(self.count(now));
            return self.step(Step::Timing);
        }
        let (mut took, due) = (0u64, now.saturating_add(DUE));
        for t in self.on.extract_if(.., |t| t.since >= since) {
            took = took.saturating_add(t.sent.saturating_sub(t.from));
            self.waiting.push(Wait { id: t.id, who: t.who, size: t.size, sent: t.sent, due });
        }
        let line = u64::try_from(self.on.len().max(FEW)).unwrap_or(u64::MAX).saturating_mul(self.usual);
        let rest = took.saturating_mul(1000).saturating_mul(REST).checked_div(line).unwrap_or(0);
        self.step(Step::Resting(now.saturating_add(rest.clamp(3000, 30_000))));
    }
}
