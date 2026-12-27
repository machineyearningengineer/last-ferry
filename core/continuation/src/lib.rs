//! Views contain data only. There is no restore action that performs a command.
#![no_std]
extern crate alloc;
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use ferry_core::{Place, Print};
use serde::{
    Deserialize, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};

// Serde also accepts an ordered sequence for a derived struct. A checkpoint
// must name its fields, including both anchors, even across schema changes.
fn object<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    struct Named<T>(core::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Named<T> {
        type Value = T;
        fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<T, M::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Named(core::marker::PhantomData))
}

fn decoded<'de, T: Deserialize<'de>>(raw: &'de [u8]) -> Result<T, &'static str> {
    let mut parser = serde_json::Deserializer::from_slice(raw);
    let parsed = object(&mut parser).map_err(|_| INVALID)?;
    parser.end().map_err(|_| INVALID)?;
    Ok(parsed)
}

#[derive(Deserialize)]
#[serde(transparent)]
struct NamedAnchor(#[serde(deserialize_with = "object")] Anchor);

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
    #[serde(deserialize_with = "object")]
    primary: Anchor,
    secondary: Option<NamedAnchor>,
    draft: Option<String>,
}

// Keep the wire allowlist independent of the local record. A future field on
// Anchor must never start travelling just because the local store needs it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PublicAnchor {
    release: Print,
    place: String,
    #[serde(default, deserialize_with = "rectangle", skip_serializing_if = "Option::is_none")]
    selection: Option<[u16; 4]>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Handoff {
    version: u8,
    recipient: Print,
    #[serde(deserialize_with = "object")]
    primary: PublicAnchor,
}

const PREVIEW_BYTES: usize = 512;

impl Checkpoint {
    /// Upgrade v1 without changing its stored bytes. Future versions remain read-only.
    pub fn decode(raw: &[u8]) -> Result<Self, &'static str> {
        if raw.len() > MAX_BYTES {
            return Err(INVALID);
        }
        let Input { version, intent, primary, secondary, draft } = decoded(raw)?;
        let secondary = secondary.map(|value| value.0);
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
    /// A choice for a missing comic page. Never replace the saved anchor.
    /// A repeated page has no unique correspondence, even at the old ordinal.
    pub fn alternative(&self, original: &[u8], candidate: &[u8]) -> Option<Anchor> {
        use ferry_core::{format::Release, list, verdict::line};
        if !matches!(self.intent, Intent::Read) || self.primary.selection.is_some() {
            return None;
        }
        let old: Release = list::open_claimed(original).ok()?;
        if Print::of(original) != self.primary.release {
            return None;
        }
        let new: Release = list::open(candidate, old.by).ok()?;
        let release = Print::of(candidate);
        if old.number >= new.number || line(&old, self.primary.release).0 != line(&new, release).0 {
            return None;
        }
        if old.files.iter().chain(&new.files).any(|f| f.whole.is_some() || f.kind.picture().is_none()) {
            return None;
        }
        let ordinal = usize::try_from(self.primary.page()?).ok()?.checked_sub(1)?;
        let page = old.files.get(ordinal)?;
        let unique = |list: &Release| {
            let mut hits = list.files.iter().enumerate().filter(|(_, f)| f.print == page.print);
            let (index, found) = hits.next()?;
            (hits.next().is_none() && found.bytes == page.bytes).then_some(index)
        };
        unique(&old)?;
        Some(Anchor { release, place: unique(&new)?.checked_add(1)?.to_string(), selection: None })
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
        if raw.len() > PREVIEW_BYTES {
            return Err(INVALID);
        }
        let Handoff { version, recipient, primary: PublicAnchor { release, place, selection } } = decoded(raw)?;
        let primary = Anchor { release, place, selection };
        if version != 1 || recipient != expected || !primary.valid(2) {
            return Err(INVALID);
        }
        Ok(Self { version: 2, intent: Intent::Preview, primary, secondary: None, draft: None })
    }
    /// Prepare a preview for a chosen recipient. This grants no access and sends nothing.
    pub fn project(&self, recipient: Print) -> Result<Vec<u8>, &'static str> {
        let Anchor { release, place, selection } = &self.primary;
        let primary = PublicAnchor { release: *release, place: place.clone(), selection: *selection };
        let bytes = serde_json::to_vec(&Handoff { version: 1, recipient, primary }).map_err(|_| INVALID)?;
        if bytes.len() > PREVIEW_BYTES {
            return Err(INVALID);
        }
        Ok(bytes)
    }
}

/// Resolve a private passage in the supplied release, file and part. Try the saved
/// release first, where the quotation must start at the saved Unicode scalar offset.
/// In an explicitly selected revision it must occur exactly once in the same part.
pub fn passage(
    place: &Place,
    saved: Print,
    selected_revision: Option<Print>,
    release: Print,
    file: u64,
    part: &str,
    text: &str,
) -> Option<usize> {
    if file != place.file || part != place.part.as_deref()? {
        return None;
    }
    place.write()?;
    let words = place.words.as_deref()?;
    if release == saved {
        let at = usize::try_from(place.characters?).ok()?;
        let (byte, _) = text.char_indices().nth(at)?;
        return text.get(byte..)?.starts_with(words).then_some(at);
    }
    if selected_revision != Some(release) {
        return None;
    }
    // Check each scalar boundary so overlapping matches also count.
    let mut matches =
        text.char_indices().enumerate().filter_map(|(n, (byte, _))| text.get(byte..)?.starts_with(words).then_some(n));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}
