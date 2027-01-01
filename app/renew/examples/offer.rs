//! For tests only: signs a build with a key everybody knows, or puts one beside an app. `offer key`, `offer sign VERSION ZIP`
//! or `offer stage APP VERSION ZIP`. Real builds need a key of the publisher's own, and it's never in this repository.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use ferry_core::{Print, SecretKey, list};
use ferry_renew::{Place, TARGET, take};
use ferry_renewal::{Build, Version};
use std::{env, fs, io::Write, path::Path, time::Duration};

fn main() {
    let told: Vec<String> = env::args().skip(1).collect();
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    let key = SecretKey::from_bytes([[1; 32], [2; 32]]);
    let build = |version: &str, zip: &[u8]| Build {
        by: key.public(),
        channel: Version::read(version).unwrap().channel().to_string(),
        version: version.into(),
        target: TARGET.into(),
        bytes: zip.len() as u64,
        print: Print::of(zip),
        notes: None,
    };
    match told[..] {
        ["key"] => println!("{}", key.public()),
        ["sign", version, zip] => {
            let signed = list::seal(&build(version, &fs::read(zip).unwrap()), &key).unwrap();
            std::io::stdout().write_all(&signed).unwrap();
        }
        ["stage", app, version, zip] => {
            let (place, zip) = (Place::new(Path::new(app)).unwrap(), fs::read(zip).unwrap());
            place.prepare().unwrap();
            take(&place, &build(version, &zip), zip.as_slice(), &place.lock(Duration::ZERO).unwrap()).unwrap();
        }
        _ => panic!("offer key, offer sign VERSION ZIP or offer stage APP VERSION ZIP"),
    }
}
