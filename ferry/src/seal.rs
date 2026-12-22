//! Fingerprints, signatures and signed lists. The rules are in spec/README.md.
use crate::{R, no};
use aws_lc_rs::{
    digest,
    rand::SystemRandom,
    signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey},
};
use serde_json::{Value, json};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

pub type Print = [u8; 32];
pub fn sha(b: &[u8]) -> Print {
    digest::digest(&digest::SHA256, b).as_ref().try_into().expect("32 bytes")
}
pub fn hex(p: &[u8]) -> String {
    p.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Print> {
    if s.len() != 64 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?
    }
    Some(out)
}
const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub fn to64(b: &[u8]) -> String {
    b.chunks(3)
        .flat_map(|c| {
            let n = c.iter().fold(0u32, |a, v| a << 8 | *v as u32) << (8 * (3 - c.len()));
            (0..=c.len()).map(move |i| ABC[(n >> (18 - 6 * i) & 63) as usize] as char)
        })
        .collect()
}
pub fn un64(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    for c in s.as_bytes().chunks(4) {
        if c.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for v in c {
            n = n << 6 | ABC.iter().position(|x| x == v)? as u32
        }
        n <<= 6 * (4 - c.len());
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

pub struct Key {
    pair: Ed25519KeyPair,
    pub id: String,
}
impl Key {
    /// This ferry's own key. Made once, and only you can read the file.
    pub fn load(home: &Path) -> R<Key> {
        let at = home.join("key");
        if !at.exists() {
            fs::create_dir_all(home)?;
            let new = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| no("couldn't make a key"))?;
            let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&at)?;
            f.write_all(new.as_ref())?;
            f.sync_all()?;
        }
        let pair = Ed25519KeyPair::from_pkcs8(&fs::read(&at)?).map_err(|_| no("the key file is damaged"))?;
        let id = to64(pair.public_key().as_ref());
        Ok(Key { pair, id })
    }
    pub fn seal(&self, body: &Value) -> Vec<u8> {
        let body = body.to_string();
        json!({ "body": body, "sig": to64(self.pair.sign(body.as_bytes()).as_ref()) }).to_string().into_bytes()
    }
}

/// What a signed list says. Checked before anything inside it is used.
pub fn signed(raw: &[u8], by: &str) -> R<Value> {
    let bad = || no("not signed by this publisher");
    let outer: Value = serde_json::from_slice(raw)?;
    let (body, sig) = (outer["body"].as_str().ok_or_else(bad)?, outer["sig"].as_str().and_then(un64).ok_or_else(bad)?);
    let key = un64(by).filter(|k| k.len() == 32).ok_or_else(bad)?;
    UnparsedPublicKey::new(&ED25519, key).verify(body.as_bytes(), &sig).map_err(|_| bad())?;
    let it: Value = serde_json::from_str(body)?;
    if it["by"] == by { Ok(it) } else { Err(bad()) }
}
/// Who a list says it's from. Not proof until `signed` agrees.
pub fn claimed(raw: &[u8]) -> Option<String> {
    let outer: Value = serde_json::from_slice(raw).ok()?;
    serde_json::from_str::<Value>(outer["body"].as_str()?).ok()?["by"].as_str().map(str::to_string)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Page {
    pub print: Print,
    pub kind: String,
    pub bytes: u64,
}
/// The pages of a release, or an error if any of them breaks the rules.
pub fn pages(release: &Value) -> R<Vec<Page>> {
    let list = release["pages"]
        .as_array()
        .filter(|p| release["kind"] == "release" && !p.is_empty() && p.len() <= 5000)
        .ok_or_else(|| no("bad list"))?;
    list.iter()
        .map(|p| {
            let (print, kind, bytes) = (
                p["print"].as_str().and_then(unhex),
                p["type"].as_str().filter(|k| ending(k).is_some()),
                p["bytes"].as_u64().filter(|n| (1..=crate::cbz::PAGE).contains(n)),
            );
            match (print, kind, bytes) {
                (Some(print), Some(kind), Some(bytes)) => Ok(Page { print, kind: kind.into(), bytes }),
                _ => Err(no("bad list")),
            }
        })
        .collect()
}
pub fn ending(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_and_back() {
        for n in 0..200usize {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(un64(&to64(&b)).unwrap(), b)
        }
        assert_eq!(un64("a"), None);
        assert_eq!(un64("a+b/"), None);
        assert_eq!(unhex(&hex(&sha(b"x"))), Some(sha(b"x")));
        assert_eq!(unhex(&"Z".repeat(64)), None)
    }
    #[test]
    fn changing_any_byte_breaks_the_seal() {
        let home = std::env::temp_dir().join(format!("ferry-key-{}", std::process::id()));
        let key = Key::load(&home).unwrap();
        assert_eq!(Key::load(&home).unwrap().id, key.id);
        std::fs::remove_dir_all(&home).unwrap();
        let body = json!({ "kind": "release", "by": key.id, "title": "Fog", "number": 1, "docks": [], "pages": [{ "print": hex(&sha(b"a")), "type": "image/png", "bytes": 1 }] });
        let raw = key.seal(&body);
        let real = signed(&raw, &key.id).unwrap();
        assert_eq!(pages(&real).unwrap().len(), 1);
        for i in 0..raw.len() {
            let mut b = raw.clone();
            b[i] ^= 1;
            if let Ok(r) = signed(&b, &key.id) {
                assert_eq!(r, real, "byte {i} changed the meaning")
            }
        }
        for (k, v) in
            [("print", json!("no")), ("bytes", json!(0)), ("bytes", json!(1u64 << 40)), ("type", json!("text/html"))]
        {
            let mut b = body.clone();
            b["pages"][0][k] = v;
            assert!(pages(&b).is_err())
        }
    }
}
