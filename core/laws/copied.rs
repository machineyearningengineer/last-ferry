//! Every way two or fewer folders can have the name already.
use ferry_integrations::copied::{Folder, Start, start};

fn every() -> Vec<Folder> {
    let bit = |n: u8, at: u8| n >> at & 1 == 1;
    (0..16).map(|n| Folder { opens: bit(n, 0), private: bit(n, 1), theirs: bit(n, 2), copied: bit(n, 3) }).collect()
}
fn each(mut law: impl FnMut(&[Folder])) {
    law(&[]);
    for one in every() {
        law(&[one]);
        every().into_iter().for_each(|two| law(&[one, two]));
    }
}

#[test]
fn a_new_copy_is_yours_alone() {
    assert_eq!(start(&[]), Start::Alone);
}
#[test]
fn it_joins_their_chapters_or_something_private_that_you_copied_too() {
    each(|all| {
        if let Start::Join(n) = start(all) {
            let to = all[n];
            assert!(to.opens && (to.theirs || to.private && to.copied), "{all:?}");
        }
    });
}
#[test]
fn if_you_keep_their_chapters_private_anywhere_the_next_one_is_private_too() {
    each(|all| {
        if all.iter().any(|one| one.opens && one.private && one.theirs) {
            assert!(matches!(start(all), Start::Join(n) if all[n].private), "{all:?}");
        }
    });
}
#[test]
fn later_chapters_stay_with_the_ones_you_have() {
    each(|all| {
        if all.iter().any(|one| one.opens && one.theirs) {
            assert!(matches!(start(all), Start::Join(n) if all[n].theirs), "{all:?}");
        }
    });
}
#[test]
fn it_never_takes_a_name_that_something_has() {
    each(|all| assert_eq!(start(all) == Start::Alone, all.is_empty(), "{all:?}"));
}
