//! The rules of Ferry, and nothing else.
//!
//! There are no files, network, clock or threads in here. `no_std` means the compiler refuses them, so nobody has to
//! remember. Everything that comes in was written by a stranger, and everything that goes out has been checked.
//!
//! A program or an app reads the bytes and draws the screen. What the bytes mean is decided here.
#![no_std]
extern crate alloc;

pub mod archive;
mod bytes;
pub mod crowd;
mod fault;
pub mod format;
pub mod have;
pub mod http;
pub mod key;
pub mod kind;
pub mod list;
pub mod name;
pub mod picture;
mod place;
pub mod print;
pub mod turns;
pub mod verdict;

pub use crowd::Crowd;
pub use fault::{Fault, Sure};
pub use format::Place;
pub use have::Have;
pub use key::{PublicKey, SecretKey};
pub use kind::Kind;
pub use picture::Picture;
pub use print::Print;
pub use turns::Turns;
