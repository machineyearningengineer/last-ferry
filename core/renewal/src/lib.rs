//! Rules for replacing an app with a newer one, and for putting the old one back. No files, no clock and no network.
#![no_std]
extern crate alloc;
mod format;
mod journal;
mod version;

use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::fmt;
use ferry_core::{PublicKey, list};
pub use format::Build;
pub use journal::{Journal, MOST_TRIES, Phase, Step};
pub use version::{Channel, Version};

/// The biggest app worth fetching.
pub const MOST_BYTES: u64 = 512 << 20;

impl Build {
    fn valid(&self) -> bool {
        let plain = |s: &str| !s.chars().any(|c| c.is_control() && c != '\n');
        Version::read(&self.version).is_some_and(|v| v.channel().to_string() == self.channel)
            && !self.target.is_empty()
            && (1..=MOST_BYTES).contains(&self.bytes)
            && self.app.len() == 40
            && self.app.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && self.notes.as_ref().is_none_or(|n| n.chars().count() <= 4000 && plain(n))
    }
}

/// What this app would take as its next version.
#[derive(Clone, Debug)]
pub struct Want<'a> {
    /// Whoever signs builds. Nobody does until the app carries a key.
    pub key: Option<PublicKey>,
    /// The version asking.
    pub mine: Version,
    /// Edge takes releases too. Stable takes nothing else.
    pub channel: Channel,
    /// The kind of computer.
    pub target: &'a str,
    /// Versions that didn't start here.
    pub failed: &'a [String],
}
/// Why a build isn't taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// The app has no key to check with.
    NoKey,
    /// Not signed by that key, or cut short, or changed.
    NotSigned,
    /// It's from the other channel.
    Channel,
    /// It's this one or an older one.
    NotNewer,
    /// It's for another kind of computer.
    Target,
    /// It was tried here and didn't start.
    Failed,
}
impl fmt::Display for No {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            No::NoKey => "This Ferry can’t check updates yet, so it won’t install one",
            No::NotSigned => "This update isn’t signed by Ferry. Nothing was installed",
            No::Channel => "This update is for the other channel. Nothing was installed",
            No::NotNewer => "This update isn’t newer than your Ferry. Nothing was installed",
            No::Target => "This update is for another kind of computer. Nothing was installed",
            No::Failed => "This version didn’t start on your Mac before, so Ferry won’t install it again",
        })
    }
}
impl core::error::Error for No {}

/// What a signed build says, if it may replace this app.
pub fn accept(raw: &[u8], want: &Want<'_>) -> Result<Build, No> {
    let build: Build = list::open(raw, want.key.ok_or(No::NoKey)?).map_err(|_| No::NotSigned)?;
    let version = Version::read(&build.version).ok_or(No::NotSigned)?;
    let checks = [
        (want.channel.takes(&version), No::Channel),
        (build.target == want.target, No::Target),
        (version.replaces(&want.mine), No::NotNewer),
        (!want.failed.contains(&build.version), No::Failed),
    ];
    checks.iter().find(|(fine, _)| !fine).map_or(Ok(build), |(_, no)| Err(*no))
}

/// One published version, as the list of them says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// `v0.1.0`
    pub tag: String,
    /// When, as 2027-01-01T00:00:00Z.
    pub published: String,
}
/// Which of these is the channel's newest: the highest number, then a release over its edge builds, then the last one
/// published. The installer chooses the same way.
pub fn newest(all: &[Seen], channel: Channel) -> Option<usize> {
    let fits = |seen: &Seen| Version::tag(&seen.tag).filter(|v| channel.takes(v));
    let all: Vec<_> = all.iter().enumerate().filter_map(|(n, seen)| Some((fits(seen)?, &seen.published, n))).collect();
    all.iter().max_by_key(|(v, published, _)| (v.number(), v.channel() == Channel::Stable, *published)).map(|x| x.2)
}
