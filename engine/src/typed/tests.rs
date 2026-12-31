use super::*;
use crate::{owner::Pass, share, shelf::Shelf};
use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
};

struct Desk {
    home: crate::entry::tests::Home,
    host: String,
    by: PublicKey,
}
impl Desk {
    /// A ferry with its door open on this computer, the way an app opens one.
    fn new(name: &str) -> Desk {
        let home = crate::entry::tests::Home::new(name);
        std::fs::create_dir_all(home.0.join("home")).unwrap();
        let (at, key) = (home.0.join("home"), disk::key(&home.0.join("home")).unwrap());
        let (by, door) = (key.public(), TcpListener::bind("127.0.0.1:0").unwrap());
        let host = door.local_addr().unwrap().to_string();
        let on = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let pass = Pass { secret: crate::owner::fresh().unwrap(), app: true, out: Some(on) };
        let desk = Desk { home, host, by };
        let (shelf, private) = (desk.shelf(), tls::server().unwrap());
        thread::spawn(move || share::run(shelf, at, key, private, door, pass));
        desk
    }
    fn at(&self) -> PathBuf {
        self.home.0.join("home")
    }
    fn shelf(&self) -> Shelf {
        Shelf::open(&self.at(), &self.home.0.join("comics").canonicalize().unwrap()).unwrap()
    }
    /// Shows a code, the way `pair` does. It can't lead to this door, so tests say where that is.
    fn code(&self) -> Code {
        let shelf = self.shelf();
        shelf.set("door", &format!("http://{}/#{}", self.host, self.by)).unwrap();
        self.home.ask("pair", serde_json::json!({})).unwrap();
        Code::read(&show(&shelf, "http://192.168.1.44:7078/#key").unwrap().unwrap()).unwrap()
    }
    fn meet(&self, code: &Code) -> R<Option<(PublicKey, Vec<u8>)>> {
        meet(&self.host, code, |_| Ok(true))
    }
}
fn other(code: &Code) -> Code {
    let secret = code.digits().parse::<u32>().unwrap() / 1024;
    Code::new((secret + 1) % SECRETS, code.door, code.last).unwrap()
}
fn secret(home: &Path) -> Vec<u8> {
    std::fs::read(home.join("ours")).unwrap()
}

#[test]
fn a_code_says_where_it_was_made() {
    assert_eq!(place("http://192.168.1.44:7078/#key"), Some((1, 44)));
    for no in [
        "http://192.168.1.44:7081/#k",
        "http://192.168.1.44:80/#k",
        "http://[::1]:7077/#k",
        "http://desk.local:7077/#k",
        "http://127.0.0.1:7077/#k",
        "http://100.100.4.9:7077/#k",
        "http://8.8.4.4:7077/#k",
    ] {
        assert_eq!(place(no), None, "{no}");
    }
}
#[test]
fn the_right_code_pairs_once_and_uses_up_the_link_too() {
    let desk = Desk::new("typed-right");
    let code = desk.code();
    assert_eq!((code.door, code.last), (1, 44));
    for file in std::fs::read_dir(desk.at()).unwrap().map(|f| f.unwrap().path()) {
        let open = std::os::unix::fs::PermissionsExt::mode(&file.metadata().unwrap().permissions()) & 0o077;
        assert!(open == 0 || file.extension().is_some_and(|end| end == "lock"), "others can read {}", file.display());
    }
    let (by, got) = desk.meet(&code).unwrap().unwrap();
    assert_eq!((by, got), (desk.by, secret(&desk.at())));
    assert!(desk.meet(&code).is_err(), "it works once");
    assert!(devices::waiting(&desk.shelf(), &desk.at()).unwrap().is_none(), "and so does the link beside it");
}
#[test]
fn a_few_wrong_tries_end_the_code_but_not_the_link() {
    let desk = Desk::new("typed-wrong");
    let code = desk.code();
    for _ in 0..TRIES {
        assert_eq!(desk.meet(&other(&code)).unwrap_err().to_string(), WRONG);
    }
    assert_eq!(desk.meet(&code).unwrap_err().to_string(), WRONG, "even the right one, by then");
    assert!(devices::waiting(&desk.shelf(), &desk.at()).unwrap().is_some());
    // A new one starts again, and the old one is no use for it.
    let new = desk.code();
    assert!(desk.meet(&code).is_err() && desk.meet(&new).unwrap().is_some());
}
#[test]
fn stopping_to_ask_you_something_leaves_the_code_working() {
    let desk = Desk::new("typed-stop");
    let code = desk.code();
    assert!(meet(&desk.host, &code, |by| Ok(by != desk.by)).unwrap().is_none());
    assert!(desk.meet(&code).unwrap().is_some());
}
#[test]
fn without_a_code_on_the_screen_somebody_with_one_is_a_stranger() {
    let desk = Desk::new("typed-none");
    let code = Code::new(7, 0, 1).unwrap();
    assert_eq!(desk.meet(&code).unwrap_err().to_string(), WRONG);
    // One that has run out is the same.
    let code = desk.code();
    let (shelf, kept) = (desk.shelf(), desk.shelf().own("pair").unwrap().unwrap());
    let old =
        kept.split(' ').enumerate().map(|(n, part)| if n == 1 { "1" } else { part }).collect::<Vec<_>>().join(" ");
    shelf.set("pair", &old).unwrap();
    assert_eq!(desk.meet(&code).unwrap_err().to_string(), WRONG);
}
/// A proof with no first word, twice, or in the open, gets what everybody else gets.
#[test]
fn a_proof_is_only_heard_after_a_first_word() {
    let desk = Desk::new("typed-order");
    desk.code();
    let (mut s, _) = tls::call(Timed::new(dial(&desk.host).unwrap(), PATIENCE).unwrap()).unwrap();
    assert!(ask(&mut s, Thing::Met(Print::of(b"x")), &desk.host).unwrap().is_none());
    let mut open = Timed::new(dial(&desk.host).unwrap(), PATIENCE).unwrap();
    let side = Side::new(b"12345678", ABOUT, b"", &[7; 64]);
    assert!(ask(&mut open, Thing::Meet(side.says()), &desk.host).unwrap().is_none());
    let kept = desk.shelf().own(NAME).unwrap().unwrap();
    assert!(kept.contains(&format!(" {TRIES} ")), "neither was a try");
}
