//! What you copy from somebody else is yours alone until you share it.
use super::{Here, TWO, both, tell};
use ferry_core::{PublicKey, SecretKey};
use std::collections::HashSet;

fn who(n: u8) -> PublicKey {
    SecretKey::from_bytes([[n; 32]; 2]).public()
}
impl Here {
    /// Where one series by this publisher goes, and whether only you see it.
    fn spot(&self, from: &str, by: u8, title: &str) -> (String, bool) {
        let want = (who(by), title.to_string());
        let spot = self.shelf.spots(from, HashSet::from([want.clone()])).unwrap().remove(&want).unwrap();
        (spot.folder, spot.private)
    }
}
fn at(folder: &str, private: bool) -> (String, bool) {
    (folder.into(), private)
}

#[test]
fn a_copy_is_private_before_any_of_it_is_here() {
    let here = Here::new(TWO);
    assert_eq!(here.spot("Ann", 7, "Moon"), at("Moon", true));
    here.put("Moon/1.cbz", &[51, 52]);
    assert!(!here.page(51));
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Moon"]));
    // You share it, and its next chapter goes with it.
    here.hide("Moon/", false);
    assert_eq!(here.spot("Ann", 7, "Moon"), at("Moon", false));
    // Even when you've taken all of it out since.
    here.gone("Moon/1.cbz");
    here.sign();
    assert_eq!(here.spot("Ann", 7, "Moon"), at("Moon", false));
    // Somebody else's by that name isn't what you chose.
    assert_eq!(here.spot("Bea", 8, "Moon"), at("Moon (Bea)", true));
}
#[test]
fn it_goes_beside_your_own() {
    let here = Here::new(TWO);
    assert_eq!(here.spot("Ann", 7, "Open"), at("Open (Ann)", true));
    here.hide("Shy/", true);
    assert_eq!(here.spot("Ann", 7, "Shy"), at("Shy (Ann)", true), "not even a private one is joined");
    assert_eq!(here.seen(), both(&["Open"], &["Shy"]));
    // It's the same one next time, whoever it comes from.
    here.put("Open (Ann)/1.cbz", &[61, 62]);
    here.sign();
    assert_eq!(here.spot("Somebody else", 7, "Open"), at("Open (Ann)", true));
}
#[test]
fn a_shelf_with_no_name_of_its_own_or_a_very_long_one_still_gives_a_short_folder() {
    let here = Here::new(TWO);
    assert_eq!(here.spot(crate::sign::UNNAMED, 7, "Open"), at("Open (copied)", true));
    let (folder, private) = here.spot(&"long ".repeat(500), 7, "Shy");
    assert!(private && folder.starts_with("Shy (long") && folder.chars().count() <= 46, "{folder}");
}
#[test]
fn a_copy_on_one_device_never_hides_your_own_when_you_pack_another() {
    let own: &[(&str, &[u32])] = &[("Mine/Open/1.cbz", &[1, 2]), ("Mine/Open/2.cbz", &[3, 4])];
    let (here, there) = (Here::new(own), Here::new(&[]));
    here.spot("Ann", 7, "Moon");
    here.put("Moon/1.cbz", &[51, 52]);
    here.sign();
    assert!(here.shelf.only_elsewhere().unwrap().is_empty(), "it's private here, so a pack has to say so");
    // Another device copied what's yours before it was one of yours.
    there.spot("Mine", 1, "Open");
    there.put("Open/1.cbz", &[1, 2]);
    there.sign();
    tell(&there, &here);
    assert_eq!(here.seen(), both(&["Open"], &["Moon"]));
    assert_eq!(here.shelf.only_elsewhere().unwrap().len(), 1);
}
