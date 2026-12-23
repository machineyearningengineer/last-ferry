//! Lists that must be accepted, and lists that must be refused. Every program that reads Ferry has to agree on all of
//! them, whatever language it's written in.
use crate::Any;
use ed25519_dalek::Signer;
use ml_dsa::{KeyExport, Keypair, MlDsa65};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};

pub(crate) fn all() -> Any<String> {
    let (key, other) = (Pair::of(1), Pair::of(2));
    let by = key.name();
    let page = json!({ "print": "ab".repeat(32), "type": "image/webp", "bytes": 1234 });
    let release =
        json!({ "kind": "release", "by": by, "title": "The Last Ferry", "number": 1, "docks": [], "pages": [page] });
    let with = |path: &str, value: Value| {
        let mut list = release.clone();
        if let Some(place) = list.pointer_mut(path) {
            *place = value;
        }
        list
    };
    let sign = |body: &str, key: &Pair| -> Any<String> {
        Ok(json!({ "body": body, "key": letters(&key.full()), "sig": letters(&key.sign(body)?.concat()) }).to_string())
    };
    let text = release.to_string();
    let halves = |key: &[u8], sig: [Vec<u8>; 2]| {
        json!({ "body": text, "key": letters(key), "sig": letters(&sig.concat()) }).to_string()
    };
    let ([mine, mine_too], [theirs, theirs_too]) = (key.sign(&text)?, other.sign(&text)?);
    let good = |list: &Value| sign(&list.to_string(), &key);
    let more = |field: &str, value: Value| {
        let mut list = release.clone();
        list[field] = value;
        list
    };

    let accept = [
        ("a plain release", good(&release)?),
        ("a page with its size and a description", {
            let mut list = release.clone();
            for (field, value) in [("wide", json!(800)), ("tall", json!(1200)), ("alt", json!("A ferry at night"))] {
                list["pages"][0][field] = value;
            }
            good(&list)?
        }),
        ("a field from the future is ignored", good(&more("mood", json!("stormy")))?),
        ("a title in any language", good(&with("/title", json!("最後の渡し船 ⛴")))?),
        ("the largest page allowed", good(&with("/pages/0/bytes", json!(64 << 20)))?),
    ];
    let raw = good(&release)?;
    let refuse = [
        ("signed by somebody else", sign(&text, &other)?),
        ("only the ML-DSA half is theirs", halves(&key.full(), [mine.clone(), theirs_too])),
        ("only the Ed25519 half is theirs", halves(&key.full(), [theirs, mine_too.clone()])),
        ("only the ML-DSA half is there", halves(&key.full(), [mine.clone(), vec![]])),
        ("only the Ed25519 half is there", halves(&key.full(), [vec![], mine_too])),
        ("the wrong key is written out", raw.replace(&letters(&key.full()), &letters(&other.full()))),
        ("no key is written out", json!({ "body": text, "sig": "AAAA" }).to_string()),
        ("a second spelling of the signature", second_spelling(&raw)),
        ("one letter changed after signing", raw.replace("Last", "Lost")),
        ("no signature", json!({ "body": release.to_string() }).to_string()),
        ("a signature with padding", raw.replace("\"}", "==\"}")),
        ("cut short", raw.chars().take(raw.chars().count() / 2).collect()),
        ("says it's from somebody else", good(&with("/by", json!(other.name())))?),
        ("no pages", good(&with("/pages", json!([])))?),
        ("a page of no bytes", good(&with("/pages/0/bytes", json!(0)))?),
        ("a page over the limit", good(&with("/pages/0/bytes", json!((64 << 20) + 1)))?),
        ("a page of a negative size", good(&with("/pages/0/bytes", json!(-1)))?),
        ("half a byte", good(&with("/pages/0/bytes", json!(1.5)))?),
        ("a page that isn't a picture", good(&with("/pages/0/type", json!("text/html")))?),
        ("a fingerprint in capitals", good(&with("/pages/0/print", json!("AB".repeat(32))))?),
        ("a fingerprint that is a path", good(&with("/pages/0/print", json!("../".repeat(21) + "x")))?),
        ("too many pages", good(&with("/pages", Value::Array(vec![page.clone(); 5001])))?),
        ("a different kind of list", good(&with("/kind", json!("library")))?),
    ];
    let lines = |all: &[(&str, String)]| {
        let lines: Vec<String> = all.iter().map(|(why, raw)| format!("    {}", json!([why, raw]))).collect();
        lines.join(",\n")
    };
    Ok(format!(
        "{{\n  \"by\": \"{by}\",\n  \"accept\": [\n{}\n  ],\n  \"refuse\": [\n{}\n  ]\n}}\n",
        lines(&accept),
        lines(&refuse)
    ))
}

/// One person's key: both halves of it. Written again here, from RFC 10073 and not from the core.
struct Pair(ml_dsa::SigningKey<MlDsa65>, ed25519_dalek::SigningKey);
impl Pair {
    fn of(seed: u8) -> Pair {
        Pair(ml_dsa::SigningKey::from_seed(&[seed; 32].into()), ed25519_dalek::SigningKey::from_bytes(&[seed; 32]))
    }
    fn full(&self) -> Vec<u8> {
        [self.0.verifying_key().to_bytes().as_slice(), self.1.verifying_key().as_bytes()].concat()
    }
    fn name(&self) -> String {
        letters(&Sha256::digest(self.full()))
    }
    fn sign(&self, body: &str) -> Any<[Vec<u8>; 2]> {
        let label = b"COMPSIG-MLDSA65-Ed25519-SHA512";
        let meant = [b"CompositeAlgorithmSignatures2025", &label[..], &[0], &Sha512::digest(body)].concat();
        let first = self.0.expanded_key().sign_deterministic(&meant, label).map_err(|_| "couldn't sign a case")?;
        Ok([first.encode().to_vec(), self.1.sign(&meant).to_bytes().to_vec()])
    }
}
/// The last letter only carries two bits that count, so the next letter along reads the same to a careless program.
fn second_spelling(raw: &str) -> String {
    let (rest, last) = raw.split_at(raw.len() - 3);
    let next = last.chars().next().map(|c| char::from_u32(u32::from(c) + 1).unwrap_or(c));
    format!("{rest}{}\"}}", next.unwrap_or('B'))
}
/// Base64 with the letters that are safe in a link, and no padding.
fn letters(raw: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bits: String = raw.iter().map(|b| format!("{b:08b}")).collect();
    let six = |chunk: &[u8]| chunk.iter().chain(b"00000").take(6).fold(0, |n, b| n * 2 + usize::from(b - b'0'));
    bits.as_bytes().chunks(6).map(|chunk| char::from(ABC[six(chunk)])).collect()
}
