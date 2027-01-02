//! Why a page or a list didn't all come.
use std::fmt;

/// Why something stopped before it was all here. What did come is kept.
#[derive(Debug)]
pub(crate) enum Stop {
    /// Somebody paused it, so nobody is asked for more.
    Held,
    /// Somebody else would be much quicker.
    Slow,
    /// They answered, and don't have it.
    Missing,
    /// They answered, and have too many guests just now.
    Full,
    /// They have it, and nobody here is waiting for it, so they'd rather not pay to send it now.
    Later,
    /// The connection went quiet, even though another line to them may still be working.
    Quiet,
    /// We couldn't save it.
    Disk(String),
}
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stop::Held => "it's paused",
            Stop::Slow => "somebody else is quicker",
            Stop::Missing => "it doesn't have that",
            Stop::Full => "it may be busy, or it isn't a ferry",
            Stop::Later => {
                "That device is on a connection that costs something. This comes once it isn’t, or if you open it"
            }
            Stop::Quiet => "it stopped answering",
            Stop::Disk(why) => why,
        })
    }
}
impl std::error::Error for Stop {}
