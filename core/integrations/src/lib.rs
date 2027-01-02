#![no_std]
//! Authority ceiling for experimental, built-in adapters. The transport checks
//! the selected connection and exact destination before sending anything.
pub mod apps;
mod head;
pub mod komga;
pub mod outside;
pub mod relay;
pub mod sync;

const KAVITA: &str = "opds:kavita-atom:0";
const MIHON: &str = "history:mihon:0";

/// Only effects explicitly reviewed for this version of the adapter.
pub fn allows(profile: &str, effect: &str) -> bool {
    match profile {
        KAVITA => {
            matches!(effect, "catalogue.read" | "page.read" | "library.keep" | "progress.read" | "progress.write")
        }
        MIHON => matches!(effect, "history.read" | "history.apply" | "history.undo"),
        _ => false,
    }
}
/// A preview is narrower still. A page request may have server-specific side effects.
pub fn preview(profile: &str, effect: &str) -> bool {
    matches!((profile, effect), (KAVITA, "catalogue.read") | (MIHON, "history.read"))
}
/// Unknown optional effects are skipped. An unknown mandatory one stops the operation.
pub fn compatible(profile: &str, major: u32, required: &[&str]) -> bool {
    major == 0 && matches!(profile, KAVITA | MIHON) && required.iter().all(|e| allows(profile, e))
}
/// All four parties have to agree, including the user for this particular action.
pub fn authorized(profile: &str, effect: &str, host: bool, offered: bool, granted: bool, chosen: bool) -> bool {
    host && offered && granted && chosen && allows(profile, effect)
}

/// Half-open interval of receipt rows for one atomic transaction. Undo walks it backwards.
pub fn batch(total: usize, committed: usize, undone: usize, limit: usize, undo: bool) -> Option<(usize, usize)> {
    if committed > total || undone > committed || limit == 0 || (!undo && undone != 0) {
        return None;
    }
    let end = committed - undone;
    Some(if undo { (end.saturating_sub(limit), end) } else { (committed, committed.saturating_add(limit).min(total)) })
}

#[cfg(kani)]
#[kani::proof]
fn each_batch_starts_at_the_durable_boundary() {
    let (total, committed, undone, limit, undo): (usize, usize, usize, usize, bool) = kani::any();
    if let Some((from, to)) = batch(total, committed, undone, limit, undo) {
        assert!(from <= to && to <= total && to - from <= limit);
        if undo {
            assert!(to + undone == committed);
            assert!(from == 0 || to - from == limit);
        } else {
            assert!(from == committed && undone == 0);
            assert!(to == total || to - from == limit);
        }
    } else {
        assert!(committed > total || undone > committed || limit == 0 || (!undo && undone != 0));
    }
}
