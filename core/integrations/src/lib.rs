#![no_std]
//! Authority ceiling for experimental, built-in adapters. The transport checks
//! the selected connection and exact destination before sending anything.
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
