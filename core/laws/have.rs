//! What has to be true of which pages somebody has.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::Have;
use proptest::{collection::vec, prelude::*};
use std::collections::BTreeSet;

proptest! {
    #[test]
    fn it_remembers_exactly_what_arrived(pages in 0..200usize, came in vec(0..260usize, 0..80)) {
        let (mut have, mut slow) = (Have::none(pages), BTreeSet::new());
        for n in came {
            have.add(n);
            slow.extend(Some(n).filter(|n| *n < pages));
        }
        prop_assert_eq!((0..260).filter(|n| have.has(*n)).collect::<BTreeSet<_>>(), slow.clone());
        prop_assert_eq!(have.count(), slow.len());
        prop_assert_eq!(Have::read(have.bits(), pages), Some(have));
    }
    #[test]
    fn a_stranger_cant_claim_a_page_that_doesnt_exist(bits in vec(any::<u8>(), 0..30), pages in 0..240usize) {
        if let Some(have) = Have::read(&bits, pages) {
            prop_assert!(bits.len() == pages.div_ceil(8) && have.count() <= pages);
            prop_assert!((pages..300).all(|n| !have.has(n)));
        }
    }
    #[test]
    fn every_page_is_asked_for_once_starting_where_you_are(pages in 1..80usize, reading in 0..100usize) {
        let (mut have, mut order) = (Have::none(pages), vec![]);
        while let Some(n) = have.next(reading) {
            have.add(n);
            order.push(n);
        }
        let from = reading.min(pages);
        prop_assert_eq!(order, (from..pages).chain(0..from).collect::<Vec<_>>());
    }
}
