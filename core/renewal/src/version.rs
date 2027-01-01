//! `0.1.0`, or `0.1.0-edge.202701011044.g24ce281`.
use alloc::string::{String, ToString};
use core::fmt;

/// Which versions somebody wants to hear about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// The latest work, tested by machines.
    Edge,
    /// Releases people have already used as Edge.
    Stable,
}
impl Channel {
    /// Reads `edge` or `stable`.
    pub fn read(word: &str) -> Option<Channel> {
        [Channel::Edge, Channel::Stable].into_iter().find(|one| one.to_string() == word)
    }
    /// A release is newer than the edge builds before it, so Edge takes both.
    pub fn takes(self, version: &Version) -> bool {
        self == Channel::Edge || version.edge.is_none()
    }
}
impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if *self == Channel::Edge { "edge" } else { "stable" })
    }
}

/// A published version. One somebody built for themselves isn't one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    number: [u32; 3],
    /// When an edge build was made, to the day or the minute.
    edge: Option<String>,
}
impl Version {
    /// One spelling only.
    pub fn read(text: &str) -> Option<Version> {
        let (number, edge) = text.split_once("-edge.").map_or((text, None), |(number, edge)| (number, Some(edge)));
        let mut parts = number.split('.').map(|part| {
            let n = part.parse::<u32>().ok()?;
            (n.to_string() == part).then_some(n)
        });
        let number = [parts.next()??, parts.next()??, parts.next()??];
        let digits = |s: &str| (8..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
        let hex = |s: &str| s.len() == 7 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let edge = match edge.map(|edge| edge.split_once(".g")) {
            None => None,
            Some(Some((when, commit))) if digits(when) && hex(commit) => Some(when.into()),
            Some(_) => return None,
        };
        parts.next().is_none().then_some(Version { number, edge })
    }
    /// The same, from `v0.1.0`.
    pub fn tag(text: &str) -> Option<Version> {
        Version::read(text.strip_prefix('v')?)
    }
    /// Where it was published.
    pub fn channel(&self) -> Channel {
        if self.edge.is_some() { Channel::Edge } else { Channel::Stable }
    }
    pub(crate) fn number(&self) -> [u32; 3] {
        self.number
    }
    /// Whether this is newer than `old`. Two that can't be told apart don't replace each other.
    pub fn replaces(&self, old: &Version) -> bool {
        if self.number != old.number {
            return self.number > old.number;
        }
        match (&self.edge, &old.edge) {
            (None, Some(_)) => true,
            (Some(new), Some(old)) if new.len() != old.len() => new.get(..8) > old.get(..8),
            (Some(new), Some(old)) => new > old,
            (_, None) => false,
        }
    }
}
