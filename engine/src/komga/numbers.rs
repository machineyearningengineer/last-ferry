//! Which number each chapter has in Mihon. Its tracker says only “read up to 12”, and it may say that weeks after it last saw
//! the list. So once a number is given out it stays with that chapter, and no other chapter ever gets it, even if the first
//! one is gone. What came later than a number is never finished by it, wherever it's put.
use crate::{
    R,
    answers::hex,
    shelf::{Series, Shelf},
};
use std::collections::{BTreeMap, BTreeSet};

/// Far more chapters than any series has. Past it, a chapter can be read but has no number.
const MOST: usize = 20_000;

/// A chapter's number in thousandths, and which time of giving out numbers it came from.
type Given = (u32, u32);
/// By the fingerprint of an edition's pages. Two editions of one chapter have the same number.
pub(super) type Numbers = BTreeMap<String, Given>;

/// A chapter, in the order of the shelf: the number it has itself, and its editions.
pub(super) struct One {
    pub(super) own: Option<u32>,
    pub(super) prints: Vec<String>,
}
impl One {
    fn given<'a>(&'a self, known: &'a Numbers) -> impl Iterator<Item = Given> + 'a {
        self.prints.iter().filter_map(|print| known.get(print).copied())
    }
}

/// What Mihon makes of a number. It keeps fewer digits than we do, so 10.1 comes back as 10.1000004.
fn there(number: u32) -> f32 {
    (f64::from(number) / 1000.0) as f32
}
fn key(series: &Series) -> String {
    format!("mihon {}", hex(&series.place))
}
pub(super) fn read(shelf: &Shelf, series: &Series) -> R<Numbers> {
    let Some(raw) = shelf.own(&key(series))? else { return Ok(Numbers::new()) };
    Ok(serde_json::from_str(&raw).map_err(|_| "The chapter numbers that Mihon has for a series are damaged")?)
}
pub(super) fn write(shelf: &Shelf, series: &Series, known: &Numbers) -> R<()> {
    shelf.set(&key(series), &serde_json::to_string(known)?)
}

/// Gives a number to what has none, and says whether anything got one.
pub(super) fn give(known: &mut Numbers, all: &[One]) -> bool {
    let time = known.values().map(|(_, time)| *time).max().unwrap_or(0).saturating_add(1);
    let mut used: BTreeSet<u32> = known.values().map(|(number, _)| there(*number).to_bits()).collect();
    // For each one, the lowest number that's given out after it, and the next one's own number.
    let (mut high, mut next, mut ahead) = (u32::MAX, None, vec![]);
    for one in all.iter().rev() {
        ahead.push((high, next));
        high = one.given(known).map(|(number, _)| number).fold(high, u32::min);
        next = one.own.or(next);
    }
    let (mut low, mut new) = (0, false);
    for (one, (high, next)) in all.iter().zip(ahead.into_iter().rev()) {
        let has = one.given(known).min();
        let got = has.or_else(|| {
            let number = pick(one.own, low, high, next, &used).filter(|_| known.len() < MOST)?;
            used.insert(there(number).to_bits());
            Some((number, time))
        });
        let Some(got) = got else { continue };
        for print in &one.prints {
            if !known.contains_key(print) && known.len() < MOST {
                known.insert(print.clone(), got);
                new = true;
            }
        }
        low = one.given(known).map(|(number, _)| number).fold(low, u32::max);
    }
    new
}
/// A number nobody has had, above `low` and below `high`: its own if that will do, or else as round as it can be. It leaves
/// the next one's own number alone if there's room before it.
fn pick(own: Option<u32>, low: u32, high: u32, next: Option<u32>, used: &BTreeSet<u32>) -> Option<u32> {
    let between = |n: u32, high: u32| there(low) < there(n) && there(n) < there(high);
    let free = |n: u32| !used.contains(&there(n).to_bits());
    let own = own.filter(|own| between(*own, high));
    if let Some(own) = own.filter(|own| free(*own)) {
        return Some(own);
    }
    // Something else had its number, so it comes right after that.
    let (from, steps) = own.map_or((low, &[1000, 100, 10, 1][..]), |own| (own, &[100, 10, 1][..]));
    let first = |high: u32| {
        steps.iter().find_map(|step| {
            let all = std::iter::successors((from / step + 1).checked_mul(*step), |n| n.checked_add(*step));
            all.take_while(|n| there(*n) < there(high)).find(|n| between(*n, high) && free(*n))
        })
    };
    next.filter(|next| *next > from && *next < high).and_then(first).or_else(|| first(high))
}

/// The number Mihon is told for each. Two that were one chapter when they got theirs can't both have it, so only the first does.
pub(super) fn told(known: &Numbers, all: &[One]) -> Vec<Option<u32>> {
    let mut seen = BTreeSet::new();
    let number = |one: &One| one.given(known).min().map(|(number, _)| number).filter(|n| seen.insert(*n));
    all.iter().map(number).collect()
}
/// Which editions “read up to this” finishes: what had a number up to there when that one was given out, and still comes no
/// later. It's where each one is in the list, and in its chapter. Nothing, if no chapter here has that number.
pub(super) fn meant(known: &Numbers, all: &[One], number: f64) -> Vec<(usize, usize)> {
    let is = |given: &Given| there(given.0).to_bits() == (number as f32).to_bits();
    let found = all.iter().enumerate().find_map(|(at, one)| Some((at, one.given(known).find(is)?)));
    let Some((last, (most, time))) = found else { return vec![] };
    let fits = |print: &String| known.get(print).is_some_and(|(number, when)| *number <= most && *when <= time);
    let upto = all.iter().enumerate().take(last + 1);
    upto.filter_map(|(at, one)| Some((at, one.prints.iter().position(fits)?))).collect()
}
/// How far you've read without a gap, and the last number there is.
pub(super) fn far(all: impl Iterator<Item = (Option<u32>, bool)>) -> (Option<u32>, Option<u32>) {
    let mut all: Vec<_> = all.filter_map(|(number, done)| Some((number?, done))).collect();
    all.sort_unstable();
    let read = all.iter().take_while(|(_, done)| *done).last();
    (read.map(|(number, _)| *number), all.last().map(|(number, _)| *number))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each is its own number if it has one, and its editions.
    fn list(all: &[(Option<f64>, &str)]) -> Vec<One> {
        let one = |(own, prints): &(Option<f64>, &str)| One {
            own: own.map(|n| (n * 1000.0).round() as u32),
            prints: prints.split(' ').map(Into::into).collect(),
        };
        all.iter().map(one).collect()
    }
    fn numbers(known: &mut Numbers, all: &[(Option<f64>, &str)]) -> Vec<f64> {
        let all = list(all);
        give(known, &all);
        assert!(!give(known, &all), "a second look gives out nothing");
        told(known, &all).into_iter().map(|n| n.map_or(-2.0, |n| f64::from(n) / 1000.0)).collect()
    }
    fn finishes(known: &Numbers, all: &[(Option<f64>, &str)], number: f64) -> String {
        let all = list(all);
        let name = |(at, print): (usize, usize)| all.get(at).and_then(|one| one.prints.get(print)).cloned();
        meant(known, &all, number).into_iter().filter_map(name).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn chapters_keep_their_own_numbers_if_they_can() {
        let new = |all: &[(Option<f64>, &str)]| numbers(&mut Numbers::new(), all);
        assert_eq!(new(&[(Some(1.0), "a"), (Some(2.5), "b"), (Some(9.0), "c")]), [1.0, 2.5, 9.0]);
        assert_eq!(new(&[(Some(1.0), "a"), (None, "b"), (None, "c"), (Some(2.0), "d")]), [1.0, 1.1, 1.2, 2.0]);
        assert_eq!(new(&[(Some(0.0), "a"), (Some(1.0), "b")]), [0.1, 1.0], "0 is how Mihon says nothing is read");
        let volumes = [(Some(1.0), "a"), (Some(2.0), "b"), (Some(1.0), "c"), (Some(2.0), "d")];
        assert_eq!(new(&volumes), [1.0, 2.0, 3.0, 4.0], "each volume starts again");
        assert_eq!(new(&[(None, "a"), (None, "b")]), [1.0, 2.0]);
        assert_eq!(new(&[(Some(3.0), "a b"), (Some(4.0), "c")]), [3.0, 4.0]);
        assert!(new(&[]).is_empty());
        let many: Vec<_> = (0..60).map(|n| (None, format!("x{n}"))).collect();
        let mut many: Vec<_> = many.iter().map(|(own, name)| (*own, name.as_str())).collect();
        many.push((Some(1.0), "z"));
        let all = new(&many);
        assert!(all.iter().zip(all.iter().skip(1)).all(|(a, b)| a < b), "there's no room before 1: {all:?}");
    }
    #[test]
    fn a_new_chapter_never_changes_what_a_number_means() {
        let mut known = Numbers::new();
        let (was, now) = ([(Some(10.0), "a"), (Some(25.0), "b"), (Some(40.0), "c")], |own| {
            [(None, "x"), (Some(10.0), "a"), (own, "y"), (Some(25.0), "b"), (Some(40.0), "c"), (None, "z")]
        });
        assert_eq!(numbers(&mut known, &was), [10.0, 25.0, 40.0]);
        assert_eq!(finishes(&known, &now(Some(12.0)), 25.0), "a b", "before the new ones have numbers");
        assert_eq!(numbers(&mut known, &now(Some(12.0))), [1.0, 10.0, 12.0, 25.0, 40.0, 41.0]);
        assert_eq!(finishes(&known, &now(Some(12.0)), 25.0), "a b");
        assert_eq!(finishes(&known, &now(Some(12.0)), 12.0), "x a y");
        assert_eq!(finishes(&known, &now(Some(12.0)), 41.0), "x a y b c z");
        for no in [0.0, 11.0, 26.0, 99.0, -2.0, f64::NAN, f64::INFINITY] {
            assert_eq!(finishes(&known, &now(None), no), "", "{no} isn't a chapter");
        }
    }
    #[test]
    fn a_number_is_never_used_again() {
        let mut known = Numbers::new();
        numbers(&mut known, &[(Some(1.0), "a"), (Some(2.0), "b")]);
        let fixed = [(Some(1.0), "a"), (Some(2.0), "c")];
        assert_eq!(finishes(&known, &fixed, 2.0), "");
        assert_eq!(numbers(&mut known, &fixed), [1.0, 2.1]);
        assert_eq!(finishes(&known, &fixed, 2.0), "", "that one's gone");
        assert_eq!(finishes(&known, &fixed, 2.1), "a c");
        let other = [(Some(1.0), "a d"), (Some(2.0), "c"), (Some(3.0), "e")];
        assert_eq!(numbers(&mut known, &other), [1.0, 2.1, 3.0], "another edition is the same chapter");
        let apart = [(Some(1.0), "a"), (Some(2.0), "c"), (Some(3.0), "e"), (Some(4.0), "d")];
        assert_eq!(numbers(&mut known, &apart), [1.0, 2.1, 3.0, -2.0], "two chapters can't have one number");
        assert_eq!(finishes(&known, &apart, 1.0), "a");
    }
    #[test]
    fn how_far_you_are_goes_by_number_and_leaves_out_what_has_none() {
        let all = [(Some(1000), true), (None, false), (Some(3000), false), (Some(2000), true)];
        assert_eq!(far(all.into_iter()), (Some(2000), Some(3000)));
        assert_eq!(far([(None, true)].into_iter()), (None, None));
    }
    /// Chapters come, go, move, join and split. Whatever Mihon says later, it never finishes a chapter that came after its
    /// number did, or one whose number was higher.
    #[test]
    fn an_old_number_never_finishes_more_than_it_did() {
        let mut seed = 7_u64;
        let mut any = |most: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % most.max(1)
        };
        for _ in 0..150 {
            let (mut known, mut all, mut count) = (Numbers::new(), Vec::<One>::new(), 0);
            // What each number meant when it was given out: every number up to it.
            let mut meant_then = BTreeMap::<u32, BTreeSet<u32>>::new();
            for _ in 0..25 {
                for _ in 0..any(4) {
                    count += 1;
                    let own = [None, Some(any(12) as u32 * 1000), Some(any(40) as u32 * 100)][any(3)];
                    all.insert(any(all.len() + 1), One { own, prints: vec![format!("p{count}")] });
                }
                if !all.is_empty() {
                    let (from, to) = (any(all.len()), any(all.len()));
                    match any(5) {
                        0 => drop(all.remove(from)),
                        1 => all.swap(from, to),
                        2 if from != to => {
                            let more = std::mem::take(&mut all[from].prints);
                            all[to].prints.extend(more);
                            all.remove(from);
                        }
                        3 if all[from].prints.len() > 1 => {
                            let prints = vec![all[from].prints.remove(0)];
                            all.insert(to, One { own: None, prints });
                        }
                        _ => {}
                    }
                }
                let before = known.clone();
                if any(3) > 0 {
                    give(&mut known, &all);
                }
                assert!(before.iter().all(|(print, was)| known.get(print) == Some(was)), "a number changed");
                let shown: Vec<u32> = told(&known, &all).into_iter().flatten().collect();
                assert_eq!(shown.iter().map(|n| there(*n).to_bits()).collect::<BTreeSet<_>>().len(), shown.len());
                let now: BTreeSet<u32> = known.values().map(|(number, _)| *number).collect();
                for number in &now {
                    let up = || now.iter().copied().filter(|n| n <= number).collect();
                    meant_then.entry(*number).or_insert_with(up);
                }
                for (number, then) in &meant_then {
                    for (at, print) in meant(&known, &all, f64::from(there(*number))) {
                        assert!(then.contains(&known[&all[at].prints[print]].0), "{number} finished something new");
                    }
                }
            }
        }
    }
}
