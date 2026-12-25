//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.
use crate::{Kind, Print, PublicKey, list::List};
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

/// The files of one release, in order.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Release {
    /// The publisher.
    pub by: PublicKey,
    /// What people see.
    pub title: String,
    /// Which version this is. The first is 1, and it goes up when it’s published again.
    pub number: u64,
    /// This is a fix. The first release of the same thing, by the same key. A reader opens the one with the highest number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<Print>,
    /// What was fixed, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Somebody else’s release that this was changed from. Only the word of whoever signed this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Item>,
    /// Other places to look. Only HTTPS addresses are followed.
    pub docks: Vec<String>,
    /// In order. A run of pieces has to add up to what its first one says.
    pub files: Vec<File>,
    /// What it is, in the publisher’s words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
}
impl List for Release {
    const KIND: &'static str = "release";
    const MOST: u64 = 4194304;
    fn by(&self) -> PublicKey {
        self.by
    }
    fn sound(&self) -> bool {
        (1..=5000).contains(&self.files.len())
            && self.files.iter().all(File::sound)
            && crate::kind::things(&self.files).is_some()
    }
}

/// What a release is. It’s only ever used to find and show things.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct About {
    /// Which one it is: “10.5”.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter: Option<String>,
    /// Which volume it’s in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u64>,
    /// A chapter’s own name, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whoever translated it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
    /// The language it’s in: “en” or “pt-BR”.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// “rtl” if it reads from right to left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    /// When it came out: 2026, 2026-12 or 2026-12-22.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// What it’s about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blurb: Option<String>,
    /// Other names for the series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<Vec<String>>,
    /// Who made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<Vec<String>>,
    /// What kind of thing it is, and who’s in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
}

/// One file in a release, or one piece of a long one.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct File {
    /// Its SHA-256, and its file name under f/.
    pub print: Print,
    /// What kind of file it is, such as image/webp: small letters, one slash, up to 100 characters. A reader says so if it can’t open one.
    #[serde(rename = "type")]
    pub kind: Kind,
    /// Exact size. A dock that sends more is cut off.
    pub bytes: u64,
    /// Pixels across, so a reader can leave the right space before it arrives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wide: Option<u64>,
    /// Pixels down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tall: Option<u64>,
    /// Description for people who can’t see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    /// This is the first piece of a file over 64 MB. The rest come straight after it, and none of them says this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<Whole>,
}
impl File {
    fn sound(&self) -> bool {
        (1..=67108864).contains(&self.bytes)
    }
}

/// What the pieces make together. Every piece is 16 MB, except the last, and they all say the same type.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Whole {
    /// SHA-256 of all of it.
    pub print: Print,
    /// How long all of it is. The pieces add up to exactly this.
    pub bytes: u64,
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
    /// The rest of a long shelf, in order. Each one is a bare list of entries, under f/.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Print>>,
}
impl List for Library {
    const KIND: &'static str = "library";
    const MOST: u64 = 16777216;
    fn by(&self) -> PublicKey {
        self.by
    }
    fn sound(&self) -> bool {
        self.parts.as_ref().is_none_or(|it| (1..=4096).contains(&it.len()))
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
