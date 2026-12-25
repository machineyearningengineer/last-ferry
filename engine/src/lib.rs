//! Everything Ferry does with files and other ferries. The command line, MCP and the apps all carry this same library.
//!
//! What things mean is decided in `core/`. This does the reading, writing and sending. Start at [`actions::ALL`].
mod about;
mod action;
pub mod actions;
mod answers;
mod approve;
mod arriving;
mod chapter;
mod coming;
mod copy;
mod crowd;
mod devices;
pub mod disk;
mod door;
mod dress;
mod entry;
mod find;
mod follow;
mod given;
mod gone;
mod guests;
pub mod handover;
mod hide;
mod invite;
mod known;
mod limit;
mod line;
mod order;
mod ours;
mod owner;
mod pack;
mod page;
mod part;
mod parts;
pub mod private;
mod reading;
mod repair;
mod room;
mod rounds;
mod scan;
mod share;
pub mod shelf;
mod sign;
mod sites;
mod spare;
mod spread;
mod theirs;
mod tls;
pub mod trial;
mod turns;
mod watch;
mod way;
mod whoami;
mod wire;

pub use page::picture;
use std::error::Error;

/// It worked, or here's why not in words for a person.
pub type R<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// A number of bytes, for a person.
pub(crate) fn size(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.0} MB", n / 1e6)
    } else {
        format!("{:.0} KB", n / 1e3)
    }
}
