//! Views contain data only. There is no restore action that performs a command.
#![no_std]
extern crate alloc;
use alloc::{string::String, vec::Vec};
use ferry_core::{Place, Print};
use serde::{Deserialize, Serialize};

/// Maximum local record size before decoding.
pub const MAX_BYTES: usize = 16 * 1024;
const INVALID: &str = "This window cannot be restored by this version of Ferry";

/// An exact release and position. Rectangles use ten-thousandths of the original page.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    /// Release identity, independent of the device or path.
    pub release: Print,
    place: String,
    #[serde(default, deserialize_with = "rectangle", skip_serializing_if = "Option::is_none")]
    selection: Option<[u16; 4]>,
}

// Omitting a selection is valid. A malformed or null selection cannot silently disappear.
fn rectangle<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[u16; 4]>, D::Error> {
    <[u16; 4]>::deserialize(d).map(Some)
}

impl Anchor {
    /// The current comic reader only restores a whole file as a page.
    pub fn page(&self) -> Option<u64> {
        let p = Place::read(&self.place)?;
        (p.page.is_none() && p.part.is_none() && p.seconds.is_none()).then_some(p.file)
    }
    fn valid(&self, version: u8) -> bool {
        self.page().is_some()
            && Place::read(&self.place).and_then(|p| p.write()).as_ref() == Some(&self.place)
            && self.selection.is_none_or(|[left, top, right, bottom]| {
                version >= 2 && left < right && top < bottom && right <= 10000 && bottom <= 10000
            })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Intent {
    Read,
    Preview,
    Compare,
    Draft,
}

/// A private, device-local window. No credentials, commands or network destinations.
#[derive(Serialize)]
pub struct Checkpoint {
    version: u8,
    intent: Intent,
    primary: Anchor,
    #[serde(skip_serializing_if = "Option::is_none")]
    secondary: Option<Anchor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    draft: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    version: u8,
    intent: Intent,
    primary: Anchor,
    secondary: Option<Anchor>,
    draft: Option<String>,
}

impl Checkpoint {
    /// Upgrade v1 without changing its stored bytes. Future versions remain read-only.
    pub fn decode(raw: &[u8]) -> Result<Self, &'static str> {
        if raw.len() > MAX_BYTES {
            return Err(INVALID);
        }
        let Input { version, intent, primary, secondary, draft } = serde_json::from_slice(raw).map_err(|_| INVALID)?;
        if !(1..=2).contains(&version)
            || !primary.valid(version)
            || secondary.as_ref().is_some_and(|a| !a.valid(version))
            || matches!(intent, Intent::Compare) != secondary.is_some()
            || matches!(intent, Intent::Draft) != draft.is_some()
            || draft.as_ref().is_some_and(|s| s.len() > 8192)
        {
            return Err(INVALID);
        }
        Ok(Self { version: 2, intent, primary, secondary, draft })
    }
    /// The primary anchor and, for comparison, the other release.
    pub fn anchors(&self) -> impl Iterator<Item = &Anchor> {
        core::iter::once(&self.primary).chain(self.secondary.iter())
    }
    /// Canonical bytes for the local store.
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        let bytes = serde_json::to_vec(self).map_err(|_| INVALID)?;
        if bytes.len() > MAX_BYTES {
            return Err(INVALID);
        }
        Ok(bytes)
    }
    /// Import only the reviewed anchor as a preview. Recipient matching is not authorization.
    pub fn receive(raw: &[u8], expected: Print) -> Result<Self, &'static str> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Handoff {
            version: u8,
            recipient: Print,
            primary: Anchor,
        }
        if raw.len() > 512 {
            return Err(INVALID);
        }
        let Handoff { version, recipient, primary } = serde_json::from_slice(raw).map_err(|_| INVALID)?;
        if version != 1 || recipient != expected || !primary.valid(2) {
            return Err(INVALID);
        }
        Ok(Self { version: 2, intent: Intent::Preview, primary, secondary: None, draft: None })
    }
    /// Prepare a preview for a chosen recipient. This grants no access and sends nothing.
    pub fn project(&self, recipient: Print) -> Result<Vec<u8>, &'static str> {
        #[derive(Serialize)]
        struct Handoff<'a> {
            version: u8,
            recipient: Print,
            primary: &'a Anchor,
        }
        serde_json::to_vec(&Handoff { version: 1, recipient, primary: &self.primary }).map_err(|_| INVALID)
    }
}
