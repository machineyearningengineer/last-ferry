//! Why a host didn't keep something, in words for whoever wrote it.
/// Why a message wasn't kept, in one word that one Ferry can tell another. Each shows words of its own for it.
#[derive(Debug)]
pub(crate) struct Refused(pub(crate) &'static str);
/// Each reason, whether it may pass, and the words for whoever wrote it.
const WHY: [(&str, bool, &str); 14] = [
    ("off", true, "Comments are off in this community just now"),
    ("paused", true, "New people can't comment in this community just now"),
    ("slow", true, "Comments are being taken slowly just now. This one is waiting its turn"),
    ("many", true, "There are a lot of reports already. They have to look at those first"),
    ("full", true, "This community is full, so nothing more can be added"),
    ("chapter", true, "This chapter is full, so nothing more can be added"),
    ("share", true, "You've said as much as one member can in this chapter"),
    ("most", true, "You've said as much as one member can in this community"),
    ("removed", true, "You can't write in this community any more"),
    ("aside", true, "What this answers is hidden just now"),
    ("gone", false, "What this answers isn't there any more"),
    ("twice", false, "You've done that already"),
    ("wrong", false, "Their Ferry couldn't read this"),
    ("other", true, "The Ferry that keeps this community didn't take this"),
];
impl Refused {
    /// From somebody else's word. One we don't know says only that it wasn't kept.
    pub(crate) fn read(word: &str) -> Self {
        Self(WHY.iter().find(|(why, ..)| *why == word).map_or("other", |(why, ..)| why))
    }
    /// Whether trying again could ever help.
    pub(crate) fn passes(&self) -> bool {
        WHY.iter().any(|(why, passes, _)| *why == self.0 && *passes)
    }
    /// Whether everything else they'd say now gets the same answer.
    pub(crate) fn stops(&self) -> bool {
        matches!(self.0, "off" | "paused" | "slow" | "full" | "most" | "removed")
    }
}
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(WHY.iter().find(|(why, ..)| *why == self.0).map_or("It wasn't kept", |(.., words)| words))
    }
}
impl std::error::Error for Refused {}
