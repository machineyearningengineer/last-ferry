//! Whether everything that comes by itself fits, and saying how much that is before it starts.
use super::*;
use crate::{entry::tests::Home, near::tests::up, ours, whoami};
use std::cell::RefCell;

const SECRET: [u8; 32] = [11; 32];

#[test]
fn nothing_comes_by_itself_unless_it_all_fits_and_you_hear_how_much_it_is() {
    let (_mac, at, key) = up("roomy-mac", &SECRET, &["One.cbz", "Two.cbz", "Three.cbz"]);
    let link = format!("http://{at}/#{key}");
    let phone = Home::new("roomy-phone");
    phone.ask("look", serde_json::json!({})).unwrap();
    let (home, root) = (phone.0.join("home"), phone.0.join("comics").canonicalize().unwrap());
    ours::join(&home, &SECRET).unwrap();
    let (shelf, me) = (Shelf::open(&home, &root).unwrap(), whoami::device(&home).unwrap());
    for (what, said) in [("name", "Mac"), ("ferry", link.as_str())] {
        shelf.say(b"mac", what, said).unwrap();
    }
    shelf.set(KIND, PHONE).unwrap();
    let said = RefCell::new(vec![]);
    let say = |text: &str| said.borrow_mut().push(text.to_string());
    let pull = |keep, all| {
        let copier = Copier { shelf: &shelf, home: &home, keep, say: &say };
        copier.pull_mine("mac", &link, all, &mut Done::default()).unwrap();
        coming::all(&shelf).unwrap().len()
    };
    assert_eq!(pull(0, true), 0, "a phone only lists them");
    let (rest, why) = offers(&shelf, &me, 0).unwrap();
    assert!(!rest.is_empty() && why.is_empty(), "how much it would be, before you turn it on: {rest}, {why}");

    shelf.set("bring", "all").unwrap();
    assert_eq!(pull(u64::MAX / 2, false), 0, "none of it comes if it doesn't all fit");
    let (rest, why) = offers(&shelf, &me, u64::MAX / 2).unwrap();
    assert!(rest.is_empty() && why.starts_with("There isn't room for all of it"), "{rest}, {why}");
    assert!(said.borrow().iter().any(|text| *text == why), "{said:?}");
    assert_eq!(pull(0, false), 3, "and it's looked at again, so it comes once there's room");
    assert!(said.borrow().iter().any(|text| text.starts_with("3 to come, ")), "{said:?}");
    assert_eq!(offers(&shelf, &me, 0).unwrap(), (String::new(), String::new()));
}
