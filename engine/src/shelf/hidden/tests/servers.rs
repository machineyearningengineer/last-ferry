//! What you keep from somebody's server is yours alone until you share it.
use super::{Here, TWO, both, tell};
use crate::shelf::same;
use ferry_core::Print;

#[test]
fn what_comes_from_a_server_is_private_from_the_first_moment() {
    let here = Here::new(TWO);
    here.shelf.keep_from(b"Kept/", "ab Komga").unwrap();
    here.put("Kept/1.cbz", &[51, 52]);
    assert!(!here.page(51));
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Kept"]));
    let here = here.again();
    TWO.iter().chain(&[("Kept/1.cbz", &[51, 52][..])]).for_each(|(path, pages)| here.put(path, pages));
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Kept"]), "the index was made again");
    // You share it, and whatever comes next is shared with it. Where it's from is still known.
    here.hide("Kept/", false);
    here.put("Kept/2.cbz", &[53, 54]);
    here.sign();
    assert!(here.page(51) && here.page(53));
    assert_eq!(here.shelf.server_of(b"Kept/").unwrap().as_deref(), Some("ab Komga"));
    assert!(here.shelf.server_of(b"Open/").unwrap().is_none());
}
#[test]
fn keeping_a_copy_never_hides_what_you_share() {
    let (here, there) = (Here::new(TWO), Here::new(TWO));
    here.shelf.keep_from(b"Kept/", "ab Komga").unwrap();
    here.put("Kept/1.cbz", &[1, 2]);
    here.put("Kept/2.cbz", &[3, 4]);
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Kept"]));
    // Another device has one by that name already, and it's shared there.
    let other = Here::new(&[("Mine/Kept/9.cbz", &[91, 92])]);
    tell(&here, &there);
    tell(&here, &other);
    assert_eq!((there.seen(), other.seen()), (both(&["Open", "Shy"], &[]), both(&["Kept"], &[])));
    // And it stays so when their indexes are made again.
    let (there, other) = (there.again(), other.again());
    TWO.iter().for_each(|(path, pages)| there.put(path, pages));
    other.put("Mine/Kept/9.cbz", &[91, 92]);
    [&there, &other].iter().for_each(|one| one.sign());
    assert_eq!((there.seen(), other.seen()), (both(&["Open", "Shy"], &[]), both(&["Kept"], &[])));
    [&there, &other].iter().for_each(|one| tell(one, &here));
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Kept"]), "hearing back opened it");
    // The very same folder on two devices is one series, so there private wins.
    let twin = Here::new(&[("Kept/9.cbz", &[91, 92])]);
    tell(&here, &twin);
    assert_eq!(twin.seen(), both(&[], &["Kept"]));
}
#[test]
fn what_comes_from_a_server_is_private_on_your_next_device_too() {
    let (here, next) = (Here::new(TWO), Here::new(&[]));
    here.shelf.keep_from(b"Kept/", "ab Komga").unwrap();
    here.put("Kept/1.cbz", &[51, 52]);
    here.sign();
    tell(&here, &next);
    next.put("Kept/1.cbz", &[51, 52]);
    assert!(!next.page(51));
    next.sign();
    assert_eq!(next.seen(), both(&[], &["Kept"]));
    next.hide("Kept/", false);
    tell(&next, &here);
    assert_eq!(here.seen(), both(&["Kept", "Open", "Shy"], &[]), "you shared it there");
}
#[test]
fn a_server_never_weakens_what_you_chose() {
    let (here, there) = (Here::new(TWO), Here::new(TWO));
    here.hide("Shy/", true);
    here.shelf.keep_from(b"Shy/", "ab Komga").unwrap();
    here.put("Shy/c.cbz", &[15, 16]);
    here.sign();
    tell(&here, &there);
    assert_eq!((here.seen(), there.seen()), (both(&["Open"], &["Shy"]), both(&["Open"], &["Shy"])));
}
#[test]
fn it_stays_private_when_you_move_it_or_your_next_device_calls_it_something_else() {
    let (here, next) = (Here::new(TWO), Here::new(&[("Else/1.cbz", &[71, 72])]));
    here.shelf.keep_from(b"Kept/", "ab Komga").unwrap();
    here.put("Kept/1.cbz", &[51, 52]);
    here.put("Kept/2.cbz", &[53, 54]);
    here.sign();
    tell(&here, &next);
    let moved: &[(&str, &[u32])] = &[("Renamed/1.cbz", &[51, 52]), ("Renamed/2.cbz", &[53, 54])];
    moved.iter().for_each(|(path, pages)| next.put(path, pages));
    assert!(!next.page(51));
    next.sign();
    assert_eq!(next.seen(), both(&["Else"], &["Renamed"]));
    here.gone("Kept/1.cbz");
    here.gone("Kept/2.cbz");
    moved.iter().for_each(|(path, pages)| here.put(path, pages));
    assert!(!here.page(51));
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Renamed"]));
    let here = here.again();
    TWO.iter().chain(moved).for_each(|(path, pages)| here.put(path, pages));
    assert!(!here.page(51));
    here.sign();
    assert_eq!(here.seen(), both(&["Open", "Shy"], &["Renamed"]));
}
#[test]
fn it_goes_beside_a_folder_you_share_on_another_device() {
    let (here, next) = (Here::new(TWO), Here::new(&[("Kept/9.cbz", &[91, 92])]));
    let apart = |n: [u32; 2]| next.shelf.apart(&same(n.map(|n| Print::of(&n.to_le_bytes()))), "Kept").unwrap();
    here.shelf.keep_from(b"Kept (Komga)/", "ab Komga").unwrap();
    here.put("Kept (Komga)/1.cbz", &[51, 52]);
    here.sign();
    assert!(apart([51, 52]).is_none(), "it hasn't heard yet");
    tell(&here, &next);
    assert_eq!(apart([51, 52]).as_deref(), Some("Kept (Komga)"));
    assert!(apart([1, 2]).is_none(), "this one never came from a server");
    here.hide("Kept (Komga)/", false);
    tell(&here, &next);
    assert!(apart([51, 52]).is_none(), "you shared it");
}
