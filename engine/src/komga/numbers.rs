//! Which number each chapter has in Mihon. Its tracker says only “read up to 12”, and it may say that weeks after it last saw
//! the list. So once a number is given out it stays with that chapter, and no other chapter ever gets it, even if the first
//! one is gone. What came later than a number is never finished by it, wherever it's put.
//!
//! Another edition of a chapter shares its number. If it turns out to be a chapter of its own, the number could mean either of
//! them, so it ends, and both start again as something new.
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
/// Which chapter has each number, by where it is in the list. Nobody, if two have it: they were one chapter when it was given
/// out, and it doesn't say which of the two you read. Pages that are there twice only count the first time.
type Held = BTreeMap<u32, Option<usize>>;
fn held(known: &Numbers, all: &[One]) -> Held {
    let (mut held, mut seen) = (Held::new(), BTreeSet::new());
    for (at, one) in all.iter().enumerate() {
        for (number, ..) in one.prints.iter().filter(|print| seen.insert(*print)).filter_map(|print| known.get(print)) {
            held.entry(*number).and_modify(|it| *it = it.filter(|it| *it == at)).or_insert(Some(at));
        }
    }
    held
}
impl One {
    /// What its editions were given, and which edition that is, as far as the number is with this chapter.
    fn given<'a>(&'a self, known: &'a Numbers, held: &'a Held, at: usize) -> impl Iterator<Item = (usize, Given)> + 'a {
        let given = self.prints.iter().enumerate().filter_map(|(n, print)| Some((n, *known.get(print)?)));
        given.filter(move |(_, given)| held.get(&given.0) == Some(&Some(at)))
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
    let mut new = part(known, all);
    let mut held = held(known, all);
    let after = all.iter().rev().scan(None, |next, one| Some(std::mem::replace(next, one.own.or(*next))));
    let after: Vec<_> = after.collect();
    let mut low = 0_u32;
    for ((at, one), next) in all.iter().enumerate().zip(after.into_iter().rev()) {
        let has = one.given(known, &held, at).map(|(_, (number, when, _))| (number, when)).next();
        let got = has.or_else(|| {
            // What's above `low` comes later in the list. If there's no room before that, it's better to be out of order than
            // to have no number, because Mihon would never sync it.
            let high = held.range(low.saturating_add(1)..).next().map_or(u32::MAX, |(number, _)| *number);
            let number = pick(one.own, low, high, next, &used).or_else(|| pick(one.own, low, u32::MAX, next, &used));
            let number = number.filter(|_| known.len() < MOST)?;
            used.insert(there(number).to_bits());
            held.insert(number, Some(at));
            Some((number, time))
        });
        let Some((number, when)) = got else { continue };
        for print in &one.prints {
            if !known.contains_key(print) && known.len() < MOST {
                known.insert(print.clone(), (number, when, time));
                new = true;
            }
        }
        low = low.max(number);
    }
    new
}
/// Ends each number that two chapters have, and all but one of a chapter that has more, because Mihon is only told one. What
/// had it gets another. It stays written down, so nobody gets it again.
fn part(known: &mut Numbers, all: &[One]) -> bool {
    let held = held(known, all);
    let mut ended: BTreeSet<u32> = held.iter().filter(|(_, at)| at.is_none()).map(|(number, _)| *number).collect();
    for (at, one) in all.iter().enumerate() {
        let has: BTreeSet<u32> = one.given(known, &held, at).map(|(_, (number, ..))| number).collect();
        let keeps = one.own.filter(|own| has.contains(own)).or(has.first().copied());
        ended.extend(has.into_iter().filter(|number| Some(*number) != keeps));
    }
    let mut last = Numbers::new();
    known.retain(|_, given| {
        let stays = !ended.contains(&given.0);
        if !stays {
            // No edition is called this.
            last.entry(given.0.to_string()).and_modify(|it| it.2 = it.2.max(given.2)).or_insert(*given);
        }
        stays
    });
    known.append(&mut last);
    !ended.is_empty()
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
