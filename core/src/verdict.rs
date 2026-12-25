//! Decisions about copies: is this one still good, will it fit, and which version is newest?
use crate::{Fault, Print, PublicKey, Sure, format::Latest, format::Release};
use alloc::{collections::BTreeSet, vec::Vec};
use core::cmp::Ordering;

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
    let here: BTreeSet<&Print> = now.iter().collect();
    match touched {
        _ if before == now => Verdict::Same,
        true => Verdict::Edited,
        false => Verdict::Damaged(before.iter().enumerate().filter(|p| !here.contains(p.1)).map(|p| p.0).collect()),
    }
}

/// Whether a copy fits and still leaves `keep` bytes alone.
pub fn fits(need: u64, keep: u64, free: u64) -> bool {
    need.checked_add(keep).is_some_and(|all| all <= free)
}

/// The number for the next version. It goes up even if the last one was forgotten, because the clock has moved on.
pub fn next_number(last: u64, seconds_since_1970: u64) -> u64 {
    last.saturating_add(1).max(seconds_since_1970)
}

/// Which chapter a release is a fix of, and how late a fix. Out of all with the same first half, the largest second half is
/// the one to read. The key is in it, so nobody else can replace yours. Everybody finds the same one, whatever they've missed.
pub fn line(release: &Release, print: Print) -> ((PublicKey, Print), (u64, Print)) {
    ((release.by, release.replaces.unwrap_or(print)), (release.number, print))
}

/// Whether a notice can be believed after the newest one we've seen from the same key. An older one means somebody is
/// hiding what's new. A different list with the same number means the key was stolen. Each comes with which of their keys
/// signed it, and that counts before the number does. Otherwise a thief could sign the highest number there is.
pub fn follows(seen: Option<&(u8, Latest)>, now: &(u8, Latest)) -> Sure<()> {
    let Some((was, seen)) = seen else { return Ok(()) };
    let (lock, now) = now;
    match lock.cmp(was) {
        Ordering::Less => Err(Fault::OldKey),
        Ordering::Greater => Ok(()),
        Ordering::Equal if now.number < seen.number => Err(Fault::Older),
        Ordering::Equal if now.number == seen.number && now.list != seen.list => Err(Fault::TwoVersions),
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
    /// Whoever has an old key can't undo its replacement, or stand in its way, whatever number they sign.
    #[kani::proof]
    fn a_replaced_key_never_counts_again() {
        let notice =
            || (kani::any(), Latest { by: kani::any(), number: kani::any(), list: Print::from_bytes(kani::any()) });
        let (seen, now): ((u8, Latest), (u8, Latest)) = (notice(), notice());
        let fine = follows(Some(&seen), &now).is_ok();
        assert!(if now.0 == seen.0 { !fine || now.1.number >= seen.1.number } else { fine == (now.0 > seen.0) });
    }
    /// Numbers only go up, whatever the clock says.
    #[kani::proof]
    fn numbers_only_go_up() {
        let (last, clock): (u64, u64) = (kani::any(), kani::any());
        assert!(next_number(last, clock) > last || last == u64::MAX);
    }
}
