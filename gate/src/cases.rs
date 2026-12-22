//! Lists that must be accepted, and lists that must be refused. Every program that reads Ferry has to agree on all of
//! them, whatever language it's written in.
use crate::Any;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};

pub(crate) fn all() -> Any<String> {
    let (key, other) = (SigningKey::from_bytes(&[1; 32]), SigningKey::from_bytes(&[2; 32]));
    let by = name(&key);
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
    let sign = |body: &str, key: &SigningKey| {
        json!({ "body": body, "sig": letters(&key.sign(body.as_bytes()).to_bytes()) }).to_string()
    };
    let good = |list: &Value| sign(&list.to_string(), &key);
    let more = |field: &str, value: Value| {
        let mut list = release.clone();
        list[field] = value;
        list
    };

    let accept = [
        ("a plain release", good(&release)),
        ("a page with its size and a description", {
            let mut list = release.clone();
            for (field, value) in [("wide", json!(800)), ("tall", json!(1200)), ("alt", json!("A ferry at night"))] {
                list["pages"][0][field] = value;
            }
            good(&list)
        }),
        ("a field from the future is ignored", good(&more("mood", json!("stormy")))),
        ("a title in any language", good(&with("/title", json!("最後の渡し船 ⛴")))),
        ("the largest page allowed", good(&with("/pages/0/bytes", json!(64 << 20)))),
    ];
    let raw = good(&release);
    let refuse = [
        ("signed by somebody else", sign(&release.to_string(), &other)),
        ("one letter changed after signing", raw.replace("Last", "Lost")),
        ("no signature", json!({ "body": release.to_string() }).to_string()),
        ("a signature with padding", raw.replace("\"}", "==\"}")),
        ("cut short", raw.chars().take(raw.chars().count() / 2).collect()),
        ("says it's from somebody else", good(&with("/by", json!(name(&other))))),
        ("no pages", good(&with("/pages", json!([])))),
        ("a page of no bytes", good(&with("/pages/0/bytes", json!(0)))),
        ("a page over the limit", good(&with("/pages/0/bytes", json!((64 << 20) + 1)))),
        ("a page of a negative size", good(&with("/pages/0/bytes", json!(-1)))),
        ("half a byte", good(&with("/pages/0/bytes", json!(1.5)))),
        ("a page that isn't a picture", good(&with("/pages/0/type", json!("text/html")))),
        ("a fingerprint in capitals", good(&with("/pages/0/print", json!("AB".repeat(32))))),
        ("a fingerprint that is a path", good(&with("/pages/0/print", json!("../".repeat(21) + "x")))),
        ("too many pages", good(&with("/pages", Value::Array(vec![page.clone(); 5001])))),
        ("a different kind of list", good(&with("/kind", json!("library")))),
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

fn name(key: &SigningKey) -> String {
    letters(key.verifying_key().as_bytes())
}
/// Base64 with the letters that are safe in a link, and no padding.
fn letters(raw: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bits: String = raw.iter().map(|b| format!("{b:08b}")).collect();
    let six = |chunk: &[u8]| chunk.iter().chain(b"00000").take(6).fold(0, |n, b| n * 2 + usize::from(b - b'0'));
    bits.as_bytes().chunks(6).map(|chunk| char::from(ABC[six(chunk)])).collect()
}
