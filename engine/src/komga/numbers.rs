//! Which number each chapter has in Mihon. Its tracker says only “read up to 12”, and it may say that weeks after it last saw
//! the list. So once a number is given out it stays with that chapter, and no other chapter ever gets it, even if the first
//! one is gone. What came later than a number is never finished by it, wherever it's put.
//!
//! Another edition of a chapter shares its number. If it turns out to be a chapter of its own, the number stays with the edition
//! that came first, and the other one starts again as something new.
use crate::{
    R,
    answers::hex,
    shelf::{Series, Shelf},
};
use std::collections::{BTreeMap, BTreeSet};

/// Far more chapters than any series has. Past it, a chapter can be read but has no number.
const MOST: usize = 20_000;

/// A chapter's number in thousandths, which time of giving out numbers that was first given out, and which time this edition
/// got it.
type Given = (u32, u32, u32);
/// By the fingerprint of an edition's pages. Two editions of one chapter have the same number.
pub(super) type Numbers = BTreeMap<String, Given>;

/// A chapter, in the order of the shelf: the number it has itself, and its editions.
pub(super) struct One {
    pub(super) own: Option<u32>,
    pub(super) prints: Vec<String>,
}
/// Which chapter has each number, by where it is in the list.
type Held = BTreeMap<u32, usize>;
/// Two that were one chapter when they got a number can't both have it. It's with the edition that came first, or if they came
/// together, with the chapter that calls itself that.
fn held(known: &Numbers, all: &[One]) -> Held {
    let mut best = BTreeMap::new();
    for (at, one) in all.iter().enumerate() {
        for (number, _, came) in one.prints.iter().filter_map(|print| known.get(print)) {
            let this = (*came, one.own != Some(*number), at);
            best.entry(*number).and_modify(|best| *best = this.min(*best)).or_insert(this);
        }
    }
    best.into_iter().map(|(number, (_, _, at))| (number, at)).collect()
}
impl One {
    /// What its editions were given, and which edition that is, as far as the number is with this chapter.
    fn given<'a>(&'a self, known: &'a Numbers, held: &'a Held, at: usize) -> impl Iterator<Item = (usize, Given)> + 'a {
        let given = self.prints.iter().enumerate().filter_map(|(n, print)| Some((n, *known.get(print)?)));
        given.filter(move |(_, given)| held.get(&given.0) == Some(&at))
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

/// Gives a number to what has none, and says whether anything changed.
pub(super) fn give(known: &mut Numbers, all: &[One]) -> bool {
    let time = known.values().map(|(_, _, came)| *came).max().unwrap_or(0).saturating_add(1);
    let mut used: BTreeSet<u32> = known.values().map(|(number, ..)| there(*number).to_bits()).collect();
    let mut held = held(known, all);
    let mut new = part(known, &held, all);
    // For each one, the lowest number that's given out after it, and the next one's own number.
    let (mut high, mut next, mut ahead) = (u32::MAX, None, vec![]);
    for (at, one) in all.iter().enumerate().rev() {
        ahead.push((high, next));
        high = one.given(known, &held, at).map(|(_, given)| given.0).fold(high, u32::min);
        next = one.own.or(next);
    }
    let mut low = 0;
    for ((at, one), (high, next)) in all.iter().enumerate().zip(ahead.into_iter().rev()) {
        let has = one.given(known, &held, at).map(|(_, (number, when, _))| (number, when)).min();
        let got = has.or_else(|| {
            let number = pick(one.own, low, high, next, &used).filter(|_| known.len() < MOST)?;
            used.insert(there(number).to_bits());
            held.insert(number, at);
            Some((number, time))
        });
        let Some((number, when)) = got else { continue };
        for print in &one.prints {
            if !known.contains_key(print) && known.len() < MOST {
                known.insert(print.clone(), (number, when, time));
                new = true;
            }
        }
        low = one.given(known, &held, at).map(|(_, given)| given.0).fold(low, u32::max);
    }
    new
}
/// Forgets the number of each edition that's in another chapter than its number, so it can get another. Nobody else gets the
/// old one, because what has it is still there.
fn part(known: &mut Numbers, held: &Held, all: &[One]) -> bool {
    let has = |(at, one): (usize, &One)| {
        one.given(known, held, at).filter_map(|(n, _)| one.prints.get(n)).cloned().collect::<Vec<_>>()
    };
    let stay: BTreeSet<String> = all.iter().enumerate().flat_map(has).collect();
    let before = known.len();
    for print in all.iter().flat_map(|one| &one.prints).filter(|print| !stay.contains(*print)) {
        known.remove(print);
    }
    known.len() < before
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

/// The number Mihon is told for each.
pub(super) fn told(known: &Numbers, all: &[One]) -> Vec<Option<u32>> {
    let held = held(known, all);
    let number = |(at, one): (usize, &One)| one.given(known, &held, at).map(|(_, given)| given.0).min();
    all.iter().enumerate().map(number).collect()
}
/// Which editions “read up to this” finishes: what had a number up to there when that one was given out, and still comes no
/// later. It's where each one is in the list, and in its chapter. Nothing, if no chapter here has that number.
pub(super) fn meant(known: &Numbers, all: &[One], number: f64) -> Vec<(usize, usize)> {
    let held = held(known, all);
    let is = |given: &Given| there(given.0).to_bits() == (number as f32).to_bits();
    let of = |at, one: &One| one.given(known, &held, at).map(|(_, given)| given).find(is);
    let found = all.iter().enumerate().find_map(|(at, one)| Some((at, of(at, one)?)));
    let Some((last, (most, time, _))) = found else { return vec![] };
    // If there are more, it's the one that came first. That's the one the number has always meant.
    let first = |(at, one): (usize, &One)| {
        let fits = one.given(known, &held, at).filter(|(_, (number, when, _))| *number <= most && *when <= time);
        fits.min_by_key(|(_, (_, _, came))| *came).map(|(n, _)| (at, n))
    };
    all.iter().enumerate().take(last + 1).filter_map(first).collect()
}
/// How far you've read without a gap, and the last number there is.
pub(super) fn far(all: impl Iterator<Item = (Option<u32>, bool)>) -> (Option<u32>, Option<u32>) {
    let mut all: Vec<_> = all.filter_map(|(number, done)| Some((number?, done))).collect();
    all.sort_unstable();
    let read = all.iter().take_while(|(_, done)| *done).last();
    (read.map(|(number, _)| *number), all.last().map(|(number, _)| *number))
}

#[cfg(test)]
mod tests;
