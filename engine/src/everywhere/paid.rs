//! A phone whose connection costs something, in a program of its own, because that's true for everything in one.
use super::*;
use crate::{entry::tests::Home, near::tests::up, ours};
use std::{
    io::{BufRead, BufReader, Write, stdin},
    process::{Command, Stdio},
};

const PAID: &str = "FERRY_TEST_PAID";
const SECRET: [u8; 32] = [9; 32];

#[test]
fn a_phone_that_pays_sends_what_you_opened_and_the_rest_later() {
    if std::env::var_os(PAID).is_some() {
        let (_phone, at, key) = up("paid-phone", &SECRET, &["One.cbz", "Two.cbz", "Three.cbz"]);
        meter(true);
        println!("\nAT {key} http://{at}/#{key}");
        let _ = stdin().read_line(&mut String::new()); // until the test has seen enough
        return;
    }
    let name = "everywhere::paid::a_phone_that_pays_sends_what_you_opened_and_the_rest_later";
    let mut again = Command::new(std::env::current_exe().unwrap());
    let again = again.args(["--exact", name, "--nocapture"]).env(PAID, "1");
    let mut phone = again.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(phone.stdout.take().unwrap()).lines().map_while(Result::ok);
    let said = lines.find(|line| line.starts_with("AT ")).unwrap();
    let [_, key, link] = said.split(' ').collect::<Vec<_>>()[..] else { panic!("{said}") };

    let desk = Home::new("paid-desk");
    desk.ask("look", serde_json::json!({})).unwrap();
    let (home, root) = (desk.0.join("home"), desk.0.join("comics").canonicalize().unwrap());
    ours::join(&home, &SECRET).unwrap();
    let shelf = Shelf::open(&home, &root).unwrap();
    shelf.set("bring", "all").unwrap();
    let copier = Copier { shelf: &shelf, home: &home, keep: 0, say: &|_| {} };
    copier.pull_mine(key, link, false, &mut Done::default()).unwrap();
    assert_eq!(coming::all(&shelf).unwrap().len(), 3, "all of it is on its way");

    assert!(carry(&root, &home).is_err());
    let waiting = coming::all(&shelf).unwrap();
    assert_eq!(waiting.len(), 3, "nobody is waiting for these, so none came");
    for note in &waiting {
        let why = note.why(&root).unwrap_or_default();
        assert!(why.starts_with("That device is on a connection that costs something"), "{}: {why}", note.title);
    }
    let last = &waiting[2];
    coming::wake(&shelf, &last.release.to_string(), Some(0)).unwrap();
    let _ = carry(&root, &home);
    assert!(shelf.here(&last.release).unwrap(), "you opened this one: {:?}", last.why(&root));
    assert_eq!(coming::all(&shelf).unwrap().len(), 2, "and only this one");

    phone.stdin.take().unwrap().write_all(b"\n").unwrap();
    assert!(phone.wait().unwrap().success());
}
