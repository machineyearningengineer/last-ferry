//! Cuts a long shelf into parts. The cuts fall where the entries say, not after so many of them, so one new chapter in
//! the middle changes one part and leaves the rest as they were.
use crate::R;
use ferry_core::{Fault, format::Item, list::PART};

/// A shelf this long or shorter is one list.
pub(crate) const SHORT: usize = 256;
/// The most entries in a part.
const MANY: usize = 1024;

/// It cuts after every entry whose release starts with a zero byte, which is about one in 256.
pub(crate) fn cut(items: &[Item]) -> R<Vec<Vec<u8>>> {
    let (mut all, mut part, mut inside) = (vec![], vec![], 0);
    for (n, item) in items.iter().enumerate() {
        let one = serde_json::to_vec(item)?;
        part.push(if part.is_empty() { b'[' } else { b',' });
        part.extend(&one);
        inside += 1;
        // Names can be long, so the next one has to fit as well. One that's too big by itself can't be shared.
        let next = items.get(n + 1).map(|next| serde_json::to_vec(next).map(|raw| raw.len())).transpose()?;
        let full = next.is_none_or(|next| part.len() + next + 2 > PART as usize);
        if full || inside == MANY || item.release.as_bytes().first() == Some(&0) {
            part.push(b']');
            if part.len() > PART as usize {
                return Err(Fault::TooBig.into());
            }
            all.push(std::mem::take(&mut part));
            inside = 0;
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;
    use ferry_core::{Print, SecretKey, list};
    use proptest::{collection::vec, prelude::*};
    use std::collections::HashSet;

    fn items(names: &[(u32, usize)]) -> Vec<Item> {
        let from = SecretKey::from_bytes([[7; 32]; 2]).public();
        let one = |&(n, long): &(u32, usize)| Item {
            from,
            release: Print::of(&n.to_le_bytes()),
            title: Some("\u{1}".repeat(long)), // six bytes each, once it's written down
            series: None,
            label: None,
            date: None,
            docks: None,
        };
        names.iter().map(one).collect()
    }
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(40))]
        /// However long the names are, every part can be read, and together they say what the shelf said.
        #[test]
        fn nothing_is_lost_in_the_cuts(names in vec((any::<u32>(), prop_oneof![9 => 0..40usize, 1 => 0..60_000usize]), 0..200)) {
            let items = items(&names);
            let parts = cut(&items).unwrap();
            let read: Vec<Item> = parts.iter().flat_map(|raw| list::part(raw, Print::of(raw)).unwrap()).collect();
            prop_assert_eq!(read, items);
        }
    }
    /// One new chapter, anywhere, and at most three parts are different. It takes a new cut, and a part that was full, to
    /// reach three.
    #[test]
    fn a_small_change_stays_small() {
        let names: Vec<(u32, usize)> = (0..5000).map(|n| (n, 9)).collect();
        let before: HashSet<Vec<u8>> = cut(&items(&names)).unwrap().into_iter().collect();
        let cuts = 5211;
        assert_eq!(Print::of(&u32::to_le_bytes(cuts)).as_bytes()[0], 0, "this one ends a part");
        for (new, at, want) in
            [(5000, 0, 1), (5000, 3671, 2), (5000, 4999, 1), (cuts, 0, 1), (cuts, 1, 2), (cuts, 3672, 3)]
        {
            let mut names = names.clone();
            names.insert(at, (new, 9));
            let after = cut(&items(&names)).unwrap();
            let sent = after.iter().filter(|part| !before.contains(*part)).count();
            assert!(after.len() > 9 && sent == want, "{new} at {at}: {sent} of {}", after.len());
        }
    }
}
