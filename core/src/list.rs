//! Signed lists. The signature covers the exact text, so it's checked before anything inside is believed.
use crate::{Fault, PublicKey, Sure, key::SecretKey};
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Something a key can sign. The types that can be signed are made from `spec/format.json`.
pub trait List: Serialize + DeserializeOwned {
    /// The word that says which list this is.
    const KIND: &'static str;
    /// The most bytes this list may take up.
    const MOST: u64;
    /// Who it says it's from.
    fn by(&self) -> PublicKey;
    /// Whether every limit in the format is kept. Some lists have none.
    fn sound(&self) -> bool {
        true
    }
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    body: String,
    key: String,
    sig: String,
}
#[derive(Deserialize)]
struct Label {
    kind: String,
    by: PublicKey,
}
#[derive(Serialize)]
struct Named<'a, L> {
    kind: &'static str,
    #[serde(flatten)]
    list: &'a L,
}

/// What a list says, once it's certain that this key signed it.
pub fn open<L: List>(raw: &[u8], by: PublicKey) -> Sure<L> {
    if !small::<L>(raw) {
        return Err(Fault::TooBig);
    }
    let envelope: Envelope = serde_json::from_slice(raw).map_err(|_| Fault::NotSigned)?;
    by.check(envelope.body.as_bytes(), &envelope.key, &envelope.sig)?;
    let label: Label = serde_json::from_str(&envelope.body).map_err(|_| Fault::BadList)?;
    if label.by != by {
        return Err(Fault::NotSigned);
    }
    if label.kind != L::KIND {
        return Err(Fault::BadList);
    }
    serde_json::from_str(&envelope.body).ok().filter(L::sound).ok_or(Fault::BadList)
}
fn small<L: List>(raw: &[u8]) -> bool {
    u64::try_from(raw.len()).is_ok_and(|n| n <= L::MOST)
}
/// The same, for a list that came without a name on the outside. It's checked against the key it claims.
pub fn open_claimed<L: List>(raw: &[u8]) -> Sure<L> {
    let envelope: Envelope = serde_json::from_slice(raw).map_err(|_| Fault::NotSigned)?;
    let label: Label = serde_json::from_str(&envelope.body).map_err(|_| Fault::BadList)?;
    open(raw, label.by)
}
/// Signs a list. It refuses to sign one that readers would turn away.
pub fn seal<L: List>(list: &L, key: &SecretKey) -> Sure<Vec<u8>> {
    if list.by() != key.public() || !list.sound() {
        return Err(Fault::BadList);
    }
    let body = serde_json::to_string(&Named { kind: L::KIND, list }).map_err(|_| Fault::BadList)?;
    let (key, sig) = (key.full(), key.sign(body.as_bytes())?);
    let raw = serde_json::to_vec(&Envelope { body, key, sig }).map_err(|_| Fault::BadList)?;
    if small::<L>(&raw) { Ok(raw) } else { Err(Fault::TooBig) }
}
