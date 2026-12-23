//! Decisions about copies: is this one still good, will it fit, and which version is newest?
use crate::{Fault, Print, Sure, format::Latest};
use alloc::{collections::BTreeSet, vec::Vec};

/// What reading a file again showed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Every page is what it was.
    Same,
    /// Somebody changed the file on purpose.
    Edited,
    /// Nobody touched the file, but these pages aren't what they were. They can be fetched again.
    Damaged(Vec<usize>),
}

/// `touched` is whether the disk says the file was written since last time.
pub fn judge(touched: bool, before: &[Print], now: &[Print]) -> Verdict {
    if before == now {
        return Verdict::Same;
    }
    if touched {
        return Verdict::Edited;
    }
    let here: BTreeSet<&Print> = now.iter().collect();
    Verdict::Damaged(before.iter().enumerate().filter(|(_, p)| !here.contains(p)).map(|(i, _)| i).collect())
}

/// Whether a copy fits and still leaves `keep` bytes alone.
pub const fn fits(need: u64, keep: u64, free: u64) -> bool {
    match need.checked_add(keep) {
        Some(all) => all <= free,
        None => false,
    }
}

/// The number for the next version. It goes up even if the last one was forgotten, because the clock has moved on.
pub fn next_number(last: u64, seconds_since_1970: u64) -> u64 {
    last.saturating_add(1).max(seconds_since_1970)
}

/// Whether a notice can be believed after the newest one we've seen from the same key. An older one means somebody is
/// hiding what's new. A different list with the same number means the key was stolen.
pub fn follows(seen: Option<&Latest>, now: &Latest) -> Sure<()> {
    match seen {
        Some(seen) if now.number < seen.number => Err(Fault::Older),
        Some(seen) if now.number == seen.number && now.list != seen.list => Err(Fault::TwoVersions),
        _ => Ok(()),
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// A copy that would eat into the space people asked us to leave is always refused.
    #[kani::proof]
    fn the_space_left_alone_is_left_alone() {
        let (need, keep, free): (u64, u64, u64) = (kani::any(), kani::any(), kani::any());
        assert_eq!(fits(need, keep, free), u128::from(need) + u128::from(keep) <= u128::from(free));
    }
    /// Numbers only go up, whatever the clock says.
    #[kani::proof]
    fn numbers_only_go_up() {
        let (last, clock): (u64, u64) = (kani::any(), kani::any());
        assert!(next_number(last, clock) > last || last == u64::MAX);
    }
}
