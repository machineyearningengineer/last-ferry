//! Who to ask for which page, when several ferries have some of a release.
//!
//! It holds no lines, bytes or clock. A program tells it what happened and when, and it says what to do next. So the same
//! decisions can be tried against thousands of pretend networks, and the ones that run on a phone are the ones that were
//! tried.
use crate::Have;
use alloc::vec::Vec;

/// How many pages one ferry is asked for at once.
pub const EACH: usize = 4;
/// How many pages arrive at once, from everybody together.
pub const HANDS: usize = 16;
/// After this many let-downs in a row, a ferry isn't asked for this release again.
pub const PATIENCE: u32 = 4;
/// Milliseconds to leave somebody alone after one let-down. It doubles each time.
const REST: u64 = 250;
/// After being full this often in a row, a minute or two, a ferry isn't asked for this release again.
pub const FULL: u32 = 16;
/// How many times quicker somebody has to be before the rest of a page is taken to them.
const QUICKER: u64 = 3;

/// What somebody said when they were asked what they have.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Said {
    /// These pages.
    Has(Have),
    /// They answered, but can't say. A dock of plain files is like that. They're asked for what nobody else has.
    Unsure,
    /// They can't be reached. If they answer later, they count again.
    Gone,
    /// No reply in time. Keep their last answer, if any.
    Quiet,
}
/// How asking somebody for a page went. A pace is millionths of a second for each kilobyte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Went {
    /// It's here, and its fingerprint is right.
    Sent(u64),
    /// Some of it came. The rest can come from anybody.
    Part(u64),
    /// We stopped it ourselves.
    Spared,
    /// Nothing came before the line closed or timed out.
    Nothing,
    /// They answered, and have too many guests just now.
    Full,
    /// They don't have this page after all.
    Missing,
    /// They can't be reached.
    Away,
    /// They sent all of it themselves, and it's wrong.
    Changed,
}
/// What to do now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    /// Ask this ferry for this page.
    Ask {
        /// Counting from 0.
        page: usize,
        /// The number [`Crowd::join`] gave them.
        who: usize,
    },
    /// Everybody worth asking is busy, resting, or hasn't answered yet.
    Wait,
    /// Every page is here, or on its way.
    Done,
    /// Nobody we know has the rest.
    Stuck,
}

struct Ferry {
    /// Nothing until they've answered.
    have: Option<Have>,
    /// Pages they turned out not to have, whatever they say.
    lacks: Have,
    sure: bool,
    busy: usize,
    pace: Option<u64>,
    /// Their line dropped in the middle of the last page.
    broke: bool,
    downs: u32,
    /// How often in a row they were full.
    full: u32,
    /// Resting until then.
    until: u64,
    /// How many pages at once it had room for, and until when we ask for no more than that.
    room: (usize, u64),
}
impl Ferry {
    const fn over(&self) -> bool {
        self.downs >= PATIENCE
    }
    /// They might send this page, now or after a rest.
    fn could(&self, page: usize) -> bool {
        !self.over() && !self.lacks.has(page) && self.have.as_ref().is_some_and(|h| h.has(page))
    }
    fn can(&self, page: usize, now: u64) -> bool {
        self.until <= now && self.could(page)
    }
}

/// Everybody who might have one release, and which of its pages still need asking for.
pub struct Crowd {
    /// Pages that are here, or on their way.
    taken: Have,
    pages: usize,
    ferries: Vec<Ferry>,
    dice: u64,
}
impl Crowd {
    /// For a release with this many pages, when these are here already. `dice` is any number, and a different one each
    /// time. When a chapter is new, everybody wants all of it at once from the only one who has it. If they all asked for
    /// the same page first, none of them would ever have something the others need.
    pub const fn new(pages: usize, here: Have, dice: u64) -> Crowd {
        Crowd { taken: here, pages, ferries: Vec::new(), dice }
    }
    /// Somebody who might have it. Asking tells them what you're after, so they're [over](Crowd::over) unless a shelf of
    /// theirs `listed` it. Even then, they first have to [say](Crowd::says) what they have.
    pub fn join(&mut self, listed: bool) -> usize {
        self.ferries.push(Ferry {
            have: None,
            lacks: Have::none(self.pages),
            sure: false,
            busy: 0,
            pace: None,
            broke: false,
            downs: if listed { 0 } else { PATIENCE },
            full: 0,
            until: 0,
            room: (EACH, 0),
        });
        self.ferries.len().saturating_sub(1)
    }
    /// Somebody still copying can tell us about more pages each time.
    pub fn says(&mut self, who: usize, said: Said) {
        if let Some(f) = self.ferries.get_mut(who).filter(|f| said != Said::Quiet || f.have.is_none()) {
            f.sure = matches!(said, Said::Has(_));
            f.have = Some(match said {
                Said::Has(have) => have,
                Said::Unsure => Have::all(self.pages),
                Said::Gone | Said::Quiet => Have::none(self.pages),
            });
        }
    }
    /// They never listed it, let us down too often, or sent something wrong. Nothing they say changes that.
    pub fn over(&self, who: usize) -> bool {
        self.ferries.get(who).is_none_or(Ferry::over)
    }

    /// The next page to ask for, and who would get it here soonest. If somebody is reading, that's the page they need
    /// next. If nobody is, it's the first page, for a cover, and then whichever the fewest ferries have, so that one of
    /// them leaving takes nothing with it. Pages with as few copies as each other go in an order of our own.
    pub fn next(&mut self, now: u64, reading: Option<usize>) -> Next {
        let left = || (0..self.pages).filter(|n| !self.taken.has(*n));
        let order = |n: usize| match reading {
            Some(at) => (usize::from(n < at), n),
            None if n == 0 => (0, 0),
            None => (self.ferries.iter().filter(|f| f.could(n)).count(), self.shuffled(n)),
        };
        let best = left().filter_map(|n| Some((order(n), n, self.soonest(n, now)?))).min();
        if let Some((_, page, who)) = best {
            self.taken.add(page);
            if let Some(f) = self.ferries.get_mut(who) {
                f.busy = f.busy.saturating_add(1);
            }
            return Next::Ask { page, who };
        }
        if left().next().is_none() {
            return Next::Done;
        }
        let hope = |f: &Ferry| f.busy > 0 || (f.have.is_none() && !f.over()) || left().any(|n| f.could(n));
        if self.ferries.iter().any(hope) { Next::Wait } else { Next::Stuck }
    }
    /// Where a page comes in our own order. It only has to look different from everybody else's.
    fn shuffled(&self, page: usize) -> usize {
        let n = u64::try_from(page).unwrap_or(u64::MAX);
        let mixed = (self.dice ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mixed = (mixed ^ (mixed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        usize::try_from(mixed >> 33).unwrap_or(page)
    }
    /// Somebody slow is only asked if waiting for somebody quick would take even longer. Whoever just hung up may do it
    /// again, so anybody else goes first.
    fn soonest(&self, page: usize, now: u64) -> Option<usize> {
        let guess = self.ferries.iter().filter_map(|f| f.pace).min().unwrap_or(1);
        let wait = |f: &Ferry| {
            let line = u64::try_from(f.busy).map_or(u64::MAX, |n| n.saturating_add(1));
            f.pace.unwrap_or(guess).saturating_mul(line).saturating_mul(if f.broke { QUICKER } else { 1 })
        };
        let able = self.ferries.iter().enumerate().filter(|(_, f)| f.can(page, now));
        let best = able.min_by_key(|(_, f)| (f.broke || !f.sure, wait(f), f.busy))?;
        let (room, until) = best.1.room;
        (best.1.busy < if now < until { room } else { EACH }).then_some(best.0)
    }
    /// Whether the rest of a page should come from somebody else, because they're free and would be much quicker. Every
    /// copy has the same bytes in the same places, so changing over costs nothing.
    pub fn better(&self, now: u64, page: usize, who: usize, pace: u64) -> bool {
        let quicker = |f: &Ferry| f.busy == 0 && f.pace.is_some_and(|p| p.saturating_mul(QUICKER) < pace);
        self.ferries.iter().enumerate().any(|(n, f)| n != who && quicker(f) && f.can(page, now))
    }
    /// How it went. Anything but the whole page puts it back, for anybody to send.
    pub fn went(&mut self, now: u64, page: usize, who: usize, went: Went) {
        if !matches!(went, Went::Sent(_)) {
            self.taken.remove(page);
        }
        // Everybody turned away together waits a time of their own, half to one and a half, so they don't come back together.
        let own = u64::try_from(self.shuffled(page) & 1023).unwrap_or(0).saturating_add(512);
        let Some(f) = self.ferries.get_mut(who) else { return };
        f.busy = f.busy.saturating_sub(1);
        match went {
            Went::Sent(pace) | Went::Part(pace) => {
                f.broke = matches!(went, Went::Part(_));
                f.pace = Some(f.pace.map_or(pace, |old| old.midpoint(pace)));
                f.full = 0;
                // Something good that was already on its way doesn't make up for something wrong.
                if !f.over() {
                    f.downs = 0;
                }
                return;
            }
            Went::Spared => return,
            // It's no let-down. They're there, and somebody will leave soon.
            Went::Full => {
                // They let some of us in, and one line is enough to finish on. Asking for more only keeps others out.
                if f.busy > 0 {
                    f.room = (f.busy, now.saturating_add(REST << 4));
                } else if f.until <= now {
                    f.until = now.saturating_add((REST << f.full.min(5)).saturating_mul(own) >> 10);
                    f.full = f.full.saturating_add(1);
                    f.downs = if f.full >= FULL { PATIENCE } else { f.downs };
                }
                return;
            }
            Went::Changed => f.downs = PATIENCE,
            Went::Missing => {
                f.lacks.add(page);
                f.full = 0;
                // They never said they had it.
                if !f.sure {
                    return;
                }
            }
            Went::Away => f.have = Some(Have::none(self.pages)),
            Went::Nothing => {}
        }
        // Several pages lost at one moment is one let-down.
        if f.until <= now {
            f.until = now.saturating_add(REST.checked_shl(f.downs).unwrap_or(u64::MAX));
            f.downs = f.downs.saturating_add(1);
        }
    }
}
