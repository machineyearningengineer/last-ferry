//! Which series here an entry is about. It only looks at what was said and which chapters are here, so devices that were
//! told the same things agree. research/proofs/Entry.tla is the model of it.
use std::collections::BTreeMap;

/// How many series with one name can each be told apart.
const SLOTS: i64 = 16;

/// A number a series can go by. The first of each sixteen comes from its name.
pub(super) struct Slot {
    pub(super) n: i64,
    /// Whether it's what the entry is about, by the last thing said, and when.
    pub(super) yes: bool,
    pub(super) at: i64,
    /// How many chapters point at it, here or not, and how many of those each series here has.
    pub(super) all: usize,
    pub(super) here: BTreeMap<i64, usize>,
}
/// One entry, as this shelf sees it.
#[derive(Default)]
pub(super) struct View {
    pub(super) slots: Vec<Slot>,
    /// For each matching series, the first number of its name and enough chapters to decide every majority.
    pub(super) series: BTreeMap<i64, (i64, usize)>,
}
/// A series that the entry is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Claim {
    pub(super) series: i64,
    pub(super) slot: i64,
    /// By its own name. If not, by most of its chapters.
    pub(super) named: bool,
    pub(super) at: i64,
}

impl View {
    /// The file count bounds the number of distinct chapters. Only count when a majority is still
    /// undecided, stopping as soon as even the largest overlap is at most half.
    pub(super) fn limits(&self) -> BTreeMap<i64, usize> {
        let mut limits = BTreeMap::<i64, usize>::new();
        for slot in self.slots.iter().filter(|slot| slot.yes) {
            for (&series, &both) in &slot.here {
                if let Some(&(name, works)) = self.series.get(&series)
                    && name != first(slot.n)
                    && both * 2 <= slot.all
                    && both * 2 <= works
                {
                    let limit = limits.entry(series).or_default();
                    *limit = (*limit).max(both * 2);
                }
            }
        }
        limits
    }
    /// The numbers of its own name that one of its chapters came with.
    fn known(&self, series: i64) -> impl Iterator<Item = &Slot> {
        let first = self.series.get(&series).map(|(first, _)| *first);
        self.slots.iter().filter(move |s| Some(s.n - s.n % SLOTS) == first && s.here.contains_key(&series))
    }
    fn claim(&self, series: i64, slot: &Slot) -> Option<Claim> {
        // The last thing said about any of them counts for the whole series.
        let counts = slot.yes && self.known(series).all(|other| other.yes || other.at <= slot.at);
        let named = self.known(series).any(|own| own.n == slot.n);
        let most = || {
            let (both, (_, chapters)) = (slot.here.get(&series)?, self.series.get(&series)?);
            // One that has this name is here, so it's that one.
            let free = !self.series.keys().any(|other| self.known(*other).any(|own| own.n == slot.n));
            (free && (both * 2 > slot.all || both * 2 > *chapters)).then_some(())
        };
        (counts && (named || most().is_some())).then_some(Claim { series, slot: slot.n, named, at: slot.at })
    }
    pub(super) fn claims(&self) -> Vec<Claim> {
        self.slots.iter().flat_map(|slot| slot.here.keys().filter_map(|series| self.claim(*series, slot))).collect()
    }
    /// The number to say something about this series on: the first of its name that no other series here goes by, or did.
    pub(super) fn own(&self, series: i64, first: i64) -> i64 {
        let claims = self.claims();
        let taken = |n: i64| {
            claims.iter().any(|c| c.slot == n && c.series != series)
                || self.series.keys().any(|other| *other != series && self.known(*other).any(|own| own.n == n))
        };
        (first..first + SLOTS).find(|n| !taken(*n)).unwrap_or(first + SLOTS - 1)
    }
    /// Whether you said that it isn't this one.
    pub(super) fn refused(&self, series: i64) -> bool {
        self.known(series).max_by_key(|own| (own.at, own.yes)).is_some_and(|own| !own.yes)
    }
}
/// The first number of a name, from any number of it.
pub(super) fn first(n: i64) -> i64 {
    n - n % SLOTS
}
