//! Everything Ferry does with files and other ferries. The command line, MCP and the apps all carry this same library.
//!
//! What things mean is decided in `core/`. This does the reading, writing and sending. Start at [`actions::ALL`].
mod about;
mod action;
pub mod actions;
mod alone;
mod answers;
mod approve;
mod apps;
mod arriving;
mod catalogue;
mod chapter;
mod coming;
mod community;
mod copy;
mod correct;
mod crowd;
mod devices;
mod discussion;
pub mod disk;
mod door;
mod dress;
mod entry;
mod everywhere;
mod feed;
mod feedback;
mod fetch;
mod find;
mod follow;
mod forget_history;
mod given;
mod gone;
mod guests;
pub mod handover;
mod hear;
mod hide;
mod history;
mod invite;
mod keep;
mod keeping;
mod known;
mod komga;
mod liking;
mod limit;
mod line;
mod looks;
mod memory;
mod near;
mod notebook;
mod opds;
mod order;
mod ours;
mod out;
mod owner;
mod pack;
mod page;
mod part;
mod parts;
mod people;
mod pile;
mod portable;
pub mod private;
mod reading;
mod recover;
mod repair;
mod room;
mod rounds;
mod scan;
mod servers;
mod share;
pub mod shelf;
mod sign;
mod sites;
mod spare;
pub mod spread;
mod sync;
mod theirs;
mod tls;
pub mod trial;
mod turns;
mod typed;
mod view;
mod wanted;
mod watch;
mod way;
mod whoami;
mod wire;

pub use fetch::kind;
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
