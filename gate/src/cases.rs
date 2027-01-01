//! Lists that must be accepted, and lists that must be refused. Every program that reads Ferry has to agree on all of
//! them, whatever language it's written in.
use crate::Any;
use ed25519_dalek::Signer;
use ml_dsa::{KeyExport, Keypair, MlDsa65};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};

/// How long every piece of a long file is, but the last.
const PIECE: u64 = 16 << 20;

pub(crate) fn all() -> Any<String> {
    // Seventeen keys with one name. Only the first sixteen may use it.
    let ([key, second, last, many], other) = ([0, 1, 15, 16].map(Pair::nth), Pair::of(99));
    let by = key.name();
    let page = json!({ "print": "ab".repeat(32), "type": "image/webp", "bytes": 1234 });
    let release = json!({ "v": 1, "kind": "release", "by": by, "title": "The Last Ferry", "number": 1, "docks": [], "files": [page] });
    let with = |path: &str, value: Value| -> Any<Value> {
        let mut list = release.clone();
        *list.pointer_mut(path).ok_or_else(|| format!("a release has no {path}"))? = value;
        Ok(list)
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

    let kind = |name: &str| good(&with("/files/0/type", json!(name))?);
    // Four whole pieces and seven bytes.
    let piece = |bytes: u64| json!({ "print": "cd".repeat(32), "type": "video/mp4", "bytes": bytes });
    let mut film: Vec<Value> = [PIECE, PIECE, PIECE, PIECE, 7].map(piece).into();
    film[0]["whole"] = json!({ "print": "ef".repeat(32), "bytes": 4 * PIECE + 7 });
    let pieces = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut all = film.clone();
        change(&mut all);
        good(&with("/files", json!(all))?)
    };

    let mut without_version = release.clone();
    without_version.as_object_mut().ok_or("a release is an object")?.remove("v");

    let raw = good(&release)?;
    let print: String = Sha256::digest(&raw).iter().map(|b| format!("{b:02x}")).collect();
    let accept = [
        ("a plain release", raw.clone()),
        ("a novel", kind("text/plain")?),
        ("an audiobook", kind("audio/mpeg")?),
        ("a film", kind("video/mp4")?),
        ("a corrected chapter", {
            let mut fix = more("number", json!(2));
            fix["replaces"] = json!(print);
            fix["note"] = json!("Page order corrected");
            good(&fix)?
        }),
        ("a translated edition naming its source", {
            let mut edition = more("was", json!({"from": other.name(), "release": "cd".repeat(32)}));
            edition["about"] = json!({"lang":"ja", "way":"rtl", "volume":1, "chapter":"2.5"});
            good(&edition)?
        }),
        ("a page with its size and a description", {
            let mut list = release.clone();
            for (field, value) in [("wide", json!(800)), ("tall", json!(1200)), ("alt", json!("A ferry at night"))] {
                list["files"][0][field] = value;
            }
            good(&list)?
        }),
        ("a field from the future is ignored", good(&more("mood", json!("stormy")))?),
        ("a page background is optional", {
            let mut list = release.clone();
            list["files"][0]["background"] = json!("ivory");
            good(&list)?
        }),
        ("a title in any language", good(&with("/title", json!("最後の渡し船 ⛴"))?)?),
        ("signed with the second key they ever had", sign(&text, &second)?),
        ("signed with their last key", sign(&text, &last)?),
        ("the largest page allowed", good(&with("/files/0/bytes", json!(64 << 20))?)?),
        ("a kind this version can't open", good(&with("/files/0/type", json!("text/html"))?)?),
        ("a kind nobody has heard of", good(&with("/files/0/type", json!("x-9/a.b_c+d-e"))?)?),
        ("the longest kind", good(&with("/files/0/type", json!(format!("a/{}", "b".repeat(98))))?)?),
        (
            "a long file between two pages",
            good(&with("/files", json!([page, film[0], film[1], film[2], film[3], film[4], page]))?)?,
        ),
        ("a long file whose last piece is as long as the rest", {
            let mut whole = film.clone();
            whole[0]["whole"]["bytes"] = json!(5 * PIECE);
            whole[4]["bytes"] = json!(PIECE);
            good(&with("/files", json!(whole))?)?
        }),
    ];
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
        ("says it's from somebody else", good(&with("/by", json!(other.name()))?)?),
        ("no pages", good(&with("/files", json!([]))?)?),
        ("a page of no bytes", good(&with("/files/0/bytes", json!(0))?)?),
        ("a page over the limit", good(&with("/files/0/bytes", json!((64 << 20) + 1))?)?),
        ("a page of a negative size", good(&with("/files/0/bytes", json!(-1))?)?),
        ("half a byte", good(&with("/files/0/bytes", json!(1.5))?)?),
        ("a novel with a charset in its type", kind("text/plain;charset=utf-8")?),
        ("an audiobook without a subtype", kind("audio/")?),
        ("a film with a space in its type", kind("video/mp 4")?),
        ("a kind in capitals", kind("Image/webp")?),
        ("a kind with no slash", kind("webp")?),
        ("a kind with two slashes", kind("image/webp/2")?),
        ("a kind with something after it", kind("text/html;charset=utf-8")?),
        ("a kind with a space", kind("text/html ")?),
        ("a kind with nothing before the slash", kind("/webp")?),
        ("a kind with nothing after the slash", kind("image/")?),
        ("a kind that starts with a dot", kind("image/.webp")?),
        ("a kind that's too long", kind(&format!("a/{}", "b".repeat(99)))?),
        ("a kind in another alphabet", kind("imаge/webp")?),
        ("a long file with a piece too few", pieces(&|all| all.truncate(4))?),
        (
            "a long file that's a byte longer than its pieces",
            pieces(&|all| all[0]["whole"]["bytes"] = json!(4 * PIECE + 8))?,
        ),
        ("a long file with a short piece in the middle", pieces(&|all| all[2]["bytes"] = json!(PIECE - 1))?),
        ("a long file of two kinds", pieces(&|all| all[3]["type"] = json!("video/webm"))?),
        ("a later piece that says it's the first", pieces(&|all| all[1]["whole"] = all[0]["whole"].clone())?),
        ("a long file with no fingerprint", pieces(&|all| all[0]["whole"] = json!({ "bytes": 4 * PIECE + 7 }))?),
        ("a picture in pieces", pieces(&|all| all.iter_mut().for_each(|p| p["type"] = json!("image/webp")))?),
        (
            "a file in pieces that fits in one",
            pieces(&|all| {
                all.truncate(4);
                all[0]["whole"]["bytes"] = json!(4 * PIECE);
            })?,
        ),
        ("a fingerprint in capitals", good(&with("/files/0/print", json!("AB".repeat(32)))?)?),
        ("a fingerprint that is a path", good(&with("/files/0/print", json!("../".repeat(21) + "x"))?)?),
        ("too many pages", good(&with("/files", Value::Array(vec![page.clone(); 5001]))?)?),
        ("a key with one it never had before it", sign(&text, &Pair { before: vec![[3; 32]], ..Pair::nth(0) })?),
        ("a key with another one to come than its name says", sign(&text, &Pair { after: [3; 32], ..Pair::nth(0) })?),
        ("more keys than a name can have", sign(&text, &many)?),
        ("a later version", good(&with("/v", json!(2))?)?),
        ("a required decoding step needs a newer reader", {
            let mut list = with("/v", json!(2))?;
            list["files"][0]["decode"] = json!("tiles");
            good(&list)?
        }),
        ("no version", good(&without_version)?),
        ("a different kind of list", good(&with("/kind", json!("library"))?)?),
    ];
    let lines = |all: &[(&str, String)]| {
        let lines: Vec<String> = all.iter().map(|(why, raw)| format!("    {}", json!([why, raw]))).collect();
        lines.join(",\n")
    };
    let lists = other_lists(&by, &print, &good)?;
    Ok(format!(
        "{{\n  \"by\": \"{by}\",\n  \"accept\": [\n{}\n  ],\n  \"refuse\": [\n{}\n  ],\n  \"lists\": {{\n{}\n  }}\n}}\n",
        lines(&accept),
        lines(&refuse),
        lists.join(",\n")
    ))
}

/// Each bad field and each future version is signed afresh. The signature alone must not decide these cases.
fn other_lists(by: &str, print: &str, sign: &dyn Fn(&Value) -> Any<String>) -> Any<Vec<String>> {
    let page = "ab".repeat(32);
    let line = json!({"x":5,"y":10,"w":35,"h":15,"say":"At dusk"});
    let item = json!({"from":by,"release":print,"title":"The Last Ferry"});
    let examples = [
        ("latest", json!({"number":1,"list":print}), "list", json!("short")),
        ("line", json!({"line":"cd".repeat(32)}), "line", json!("CD".repeat(32))),
        (
            "library",
            json!({"number":1,"name":"Stories","items":[item],"parts":["de".repeat(32)]}),
            "parts",
            json!(["short"]),
        ),
        ("words", json!({"release":print,"lang":"en","name":"Ana","pages":{(page):[line]}}), "lang", json!(1)),
        ("claim", json!({"number":1,"release":print,"at":"https://dock.example"}), "at", json!("nowhere")),
        (
            "comment",
            json!({"to":by,"number":1,"about":print,"name":"Ana","say":"Hello","place":{"file":1}}),
            "place",
            json!({"file":"one"}),
        ),
        ("decision", json!({"to":by,"number":1,"action":"rules","preset":"normal","pause":0}), "pause", json!(true)),
        (
            "response",
            json!({"to":by,"number":2,"about":print,"comment":"ef".repeat(32),"action":"vote"}),
            "comment",
            json!("short"),
        ),
        ("rate", json!({"to":by,"number":3,"about":"release","of":print,"answer":"good"}), "answer", json!(1)),
    ];
    let mut lists = Vec::new();
    for (kind, fields, field, wrong) in examples {
        let mut body = json!({"v":1,"kind":kind,"by":by});
        body.as_object_mut().ok_or("a list is an object")?.extend(fields.as_object().ok_or("expected fields")?.clone());
        let mut bad = body.clone();
        bad[field] = wrong;
        let mut later = body.clone();
        later["mood"] = json!("stormy");
        let accept = [(format!("a signed {kind}"), &body), ("a field from the future is ignored".into(), &later)];
        let accept = accept.into_iter().map(|(why, body)| {
            let raw = sign(body)?;
            // Only these three are ever pointed at by what they say, so only these have an ID.
            let named = matches!(kind, "comment" | "decision" | "response");
            Ok(if named { json!([why, raw, id(body)]) } else { json!([why, raw]) })
        });
        let accept = accept.collect::<Any<Vec<Value>>>()?;
        body["v"] = json!(2);
        let cases = json!({
            "accept": accept,
            "refuse": [[format!("invalid {field}"), sign(&bad)?], ["a later version", sign(&body)?]]
        });
        lists.push(format!("    \"{kind}\": {cases}"));
    }
    Ok(lists)
}

/// A message's ID, worked out from the spec and not from the core.
fn id(body: &Value) -> String {
    let text = body.to_string();
    let rest = text.splitn(3, ',').nth(2).unwrap_or_default();
    Sha256::digest(format!("{{{rest}")).iter().map(|b| format!("{b:02x}")).collect()
}

/// One person's key: both halves of it, and what stands for the keys before and after. Written again here, from the spec
/// and RFC 10073 and not from the core.
struct Pair {
    before: Vec<[u8; 32]>,
    first: ml_dsa::SigningKey<MlDsa65>,
    second: ed25519_dalek::SigningKey,
    after: [u8; 32],
}
impl Pair {
    fn of(seed: u8) -> Pair {
        let first = ml_dsa::SigningKey::from_seed(&[seed; 32].into());
        Pair { before: vec![], first, second: ed25519_dalek::SigningKey::from_bytes(&[seed; 32]), after: [0; 32] }
    }
    /// Key number `lock` of the same person.
    fn nth(lock: u8) -> Pair {
        let print = |lock: u8| <[u8; 32]>::from(Sha256::digest(Pair::of(lock + 1).both()));
        let mut after = [0; 32];
        for later in (lock + 1..17).rev() {
            after = Sha256::digest([print(later), after].concat()).into();
        }
        Pair { before: (0..lock).map(print).collect(), after, ..Pair::of(lock + 1) }
    }
    fn both(&self) -> Vec<u8> {
        [self.first.verifying_key().to_bytes().as_slice(), self.second.verifying_key().as_bytes()].concat()
    }
    fn full(&self) -> Vec<u8> {
        [&self.before.concat(), &self.both(), &self.after[..]].concat()
    }
    fn name(&self) -> String {
        let mut name = Sha256::digest([&Sha256::digest(self.both())[..], &self.after].concat());
        for before in self.before.iter().rev() {
            name = Sha256::digest([&before[..], &name].concat());
        }
        letters(&name)
    }
    fn sign(&self, body: &str) -> Any<[Vec<u8>; 2]> {
        let label = b"COMPSIG-MLDSA65-Ed25519-SHA512";
        let meant = [b"CompositeAlgorithmSignatures2025", &label[..], &[0], &Sha512::digest(body)].concat();
        let first = self.first.expanded_key().sign_deterministic(&meant, label).map_err(|_| "couldn't sign a case")?;
        Ok([first.encode().to_vec(), self.second.sign(&meant).to_bytes().to_vec()])
    }
}
/// The last letter only carries two bits that count, so the next letter along reads the same to a careless program.
fn second_spelling(raw: &str) -> String {
    let (rest, last) = raw.split_at(raw.len() - 3);
    let next = char::from(last.as_bytes()[0] + 1);
    format!("{rest}{}\"}}", next)
}
/// Base64 with the letters that are safe in a link, and no padding.
fn letters(raw: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bits: String = raw.iter().map(|b| format!("{b:08b}")).collect();
    let six = |chunk: &[u8]| chunk.iter().chain(b"00000").take(6).fold(0, |n, b| n * 2 + usize::from(b - b'0'));
    bits.as_bytes().chunks(6).map(|chunk| char::from(ABC[six(chunk)])).collect()
}
