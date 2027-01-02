//! For tests only: signs a build with a key everybody knows, or puts one beside an app. `offer key`, `offer sign VERSION ZIP`
//! or `offer stage APP VERSION ZIP`. Real builds need a key of the publisher's own, and it's never in this repository.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
use ferry_core::{Print, SecretKey, list};
use ferry_renew::{Place, Promise, TARGET, seal, take};
use ferry_renewal::{Build, Version};
use std::{env, fs, io::Write, path::Path, process::Command, time::Duration};

fn main() {
    let told: Vec<String> = env::args().skip(1).collect();
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    let key = SecretKey::from_bytes([[1; 32], [2; 32]]);
    let promise = |version: &str, zip: &str| {
        let (raw, out) = (fs::read(zip).unwrap(), Path::new(zip).with_extension("out"));
        assert!(Command::new("/usr/bin/ditto").args(["-x", "-k", zip]).arg(&out).status().unwrap().success());
        let app = fs::read_dir(&out).unwrap().map(|e| e.unwrap().path()).find(|at| at.extension().is_some());
        let app = seal(&app.unwrap()).unwrap().print;
        fs::remove_dir_all(out).unwrap();
        let build = Build {
            by: key.public(),
            channel: Version::read(version).unwrap().channel().to_string(),
            version: version.into(),
            target: TARGET.into(),
            bytes: raw.len() as u64,
            print: Print::of(&raw),
            app,
            notes: None,
        };
        let raw = list::seal(&build, &key).unwrap();
        Promise { build, raw }
    };
    match told[..] {
        ["key"] => println!("{}", key.public()),
        ["sign", version, zip] => {
            std::io::stdout().write_all(&promise(version, zip).raw).unwrap();
        }
        ["stage", app, version, zip] => {
            let (place, promise) = (Place::new(Path::new(app)).unwrap(), promise(version, zip));
            place.prepare().unwrap();
            let zip = fs::File::open(zip).unwrap();
            take(&place, &promise, zip, &place.lock(Duration::ZERO).unwrap()).unwrap();
        }
        _ => panic!("offer key, offer sign VERSION ZIP or offer stage APP VERSION ZIP"),
    }
}
