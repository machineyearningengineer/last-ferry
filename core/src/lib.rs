//! Ferry's rules interpret untrusted bytes. Apps handle files, networking and display.
//! The core uses `no_std` to stay independent of the clock, threads and operating system.
#![no_std]
extern crate alloc;

// Keep each case beside its meaning, including in the generated API documentation.
macro_rules! cases {
    ($(#[$attr:meta])* pub enum $name:ident { $($case:ident $(($($ty:ty),+))? => $doc:literal,)* }) => {
        $(#[$attr])*
        pub enum $name { $(#[doc = $doc] $case $(($($ty),+))?,)* }
    };
}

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
