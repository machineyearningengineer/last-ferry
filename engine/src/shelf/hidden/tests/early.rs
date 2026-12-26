//! Comics that can be opened before the look is over.
use super::*;

/// The index was thrown away and the folder has another name, so only one of its chapters says you chose it. Until that one
/// has been read, the others can be opened here, and nobody else hears of them.
#[test]
fn nobody_sees_a_chapter_that_was_signed_before_the_rest_was_read() {
    let here = Here::new(TWO);
    here.hide("Shy/", true);
    let here = here.again();
    let key = SecretKey::from_bytes([[1; 32]; 2]);
    for (path, pages) in [("New/1.cbz", [1, 2]), ("New/2.cbz", [5, 6]), ("New/3.cbz", [11, 12])] {
        let change = here.shelf.begin().unwrap();
        here.put(path, &pages);
        crate::sign::early(&here.shelf, &key, &[&Path::new("/comics").join(path)]).unwrap();
        change.commit().unwrap();
        let mut all = here.shelf.works(&[], 9).unwrap().into_iter();
        let print = all.find(|w| path.contains(&format!("/{}.", w.title))).unwrap().release;
        assert!(!here.page(pages[0]) && !here.shelf.shows(&print.expect("it can be opened")).unwrap());
    }
    // Somebody else signs before the look is over. That doesn't end it.
    here.sign();
    assert_eq!(here.seen(), both(&[], &["New"]));
    here.shelf.set("known", "1").unwrap();
    here.sign();
    assert_eq!(here.seen(), both(&[], &["New"]));
    assert!(!here.page(1) && !here.page(5) && !here.shelf.held().unwrap());
}
