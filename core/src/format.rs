//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.
use crate::{Picture, Print, PublicKey, list::List};
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// The newest thing this key has signed. The only file in Ferry that ever changes.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Latest {
    /// Whoever signed it.
    pub by: PublicKey,
    /// Only goes up. A lower one is ignored.
    pub number: u64,
    /// Fingerprint of the newest list: a shelf, or one release.
    pub list: Print,
}
impl List for Latest {
    const KIND: &'static str = "latest";
    const MOST: u64 = 8192;
    fn by(&self) -> PublicKey {
        self.by
    }
}

/// A ferry proves that it's the one on the other end of this private line.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Line {
    /// The ferry.
    pub by: PublicKey,
    /// Fingerprint of a secret only the two ends of this line know.
    pub line: Print,
}
impl List for Line {
    const KIND: &'static str = "line";
    const MOST: u64 = 8192;
    fn by(&self) -> PublicKey {
        self.by
    }
}

/// The pages of one release, in reading order.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Release {
    /// The publisher.
    pub by: PublicKey,
    /// What people see.
    pub title: String,
    /// Which edition this is. Goes up when it’s published again.
    pub number: u64,
    /// Other places to look. Only HTTPS addresses are followed.
    pub docks: Vec<String>,
    /// In reading order.
    pub pages: Vec<Page>,
}
impl List for Release {
    const KIND: &'static str = "release";
    const MOST: u64 = 4194304;
    fn by(&self) -> PublicKey {
        self.by
    }
    fn sound(&self) -> bool {
        (1..=5000).contains(&self.pages.len()) && self.pages.iter().all(Page::sound)
    }
}

/// One picture in a release.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    /// The picture’s SHA-256, and its file name under f/.
    pub print: Print,
    /// image/avif, image/webp, image/png or image/jpeg.
    #[serde(rename = "type")]
    pub picture: Picture,
    /// Exact size. A dock that sends more is cut off.
    pub bytes: u64,
    /// Pixels across, so a reader can leave the right space before the page arrives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wide: Option<u64>,
    /// Pixels down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tall: Option<u64>,
    /// Description for people who can’t see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}
impl Page {
    fn sound(&self) -> bool {
        (1..=67108864).contains(&self.bytes)
    }
}

/// A list of works somebody keeps or publishes.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Library {
    /// Whoever owns the shelf.
    pub by: PublicKey,
    /// What people see.
    pub name: String,
    /// Goes up with every change.
    pub number: u64,
    /// In the owner’s order. Never sorted by label.
    pub items: Vec<Item>,
}
impl List for Library {
    const KIND: &'static str = "library";
    const MOST: u64 = 16777216;
    fn by(&self) -> PublicKey {
        self.by
    }
}

/// One release on a shelf. Only from and release are proof. The rest is for display.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Item {
    /// The original publisher, not the shelf’s owner.
    pub from: PublicKey,
    /// Which release.
    pub release: Print,
    /// Shown before the release is fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Groups chapters together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// “10.5” or “Extra”.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// For people. Decides nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Other places to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docks: Option<Vec<String>>,
}
