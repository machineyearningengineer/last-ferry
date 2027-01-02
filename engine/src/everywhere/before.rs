//! A shelf from before Ferry wrote down what was here.
use super::*;
use crate::{entry::tests::Home, near::tests::up, ours};

#[test]
fn what_an_older_ferry_had_here_stays_deleted_too() {
    let secret = [12; 32];
    let (_mac, at, key) = up("before-mac", &secret, &["One.cbz", "Two.cbz"]);
    let link = format!("http://{at}/#{key}");
    let phone = Home::new("before-phone");
    phone.put("One.cbz", 1); // the same pages as on the Mac
    phone.put("Mine.cbz", 9);
    phone.ask("look", serde_json::json!({})).unwrap();
    let (home, root) = (phone.0.join("home"), phone.0.join("comics").canonicalize().unwrap());
    assert!(Shelf::open(&home, &root).unwrap().never_wrote().unwrap() > 1, "an older one had none of these");

    std::fs::remove_file(root.join("One.cbz")).unwrap();
    phone.ask("look", serde_json::json!({})).unwrap();
    ours::join(&home, &secret).unwrap();
    let shelf = Shelf::open(&home, &root).unwrap();
    for (what, said) in [("name", "Mac"), ("ferry", link.as_str())] {
        shelf.say(b"mac", what, said).unwrap();
    }
    shelf.set("bring", "all").unwrap();
    let copier = Copier { shelf: &shelf, home: &home, keep: 0, say: &|_| {} };
    copier.pull_mine("mac", &link, false, &mut Done::default()).unwrap();
    let names: Vec<String> = coming::all(&shelf).unwrap().into_iter().map(|note| note.title).collect();
    assert_eq!(names, ["Two"], "only the other one comes");
}
