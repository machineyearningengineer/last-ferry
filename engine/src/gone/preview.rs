//! The list shown before approving a removal or restore.
use super::{R, Removal, Shelf, everything, many};
use crate::shelf::shown;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// What `undo` would bring back.
pub(crate) fn undoes(shelf: &Shelf, id: &str) -> R<Vec<Removal>> {
    id.parse().map_or(Ok(vec![]), |at| shelf.removal(at))
}
/// How many chapters, and from which series.
pub(crate) fn told(all: &[Removal]) -> String {
    let mut names = BTreeMap::<&str, usize>::new();
    for one in all {
        *names.entry(if one.series.is_empty() { &one.title } else { &one.series }).or_default() += 1;
    }
    let names: Vec<String> = names.iter().map(|(name, n)| format!("{n} of {}", shown(name))).collect();
    let count = many(all.len() as u64, "chapter");
    if names.is_empty() { count } else { format!("{count}: {}", names.join(" and ")) }
}
/// What's in the hidden folder, or about to be, in words that change when it does.
pub(crate) fn stands(shelf: &Shelf) -> R<BTreeSet<String>> {
    let count = |at: &Path| fs::read_dir(at).into_iter().flatten().count();
    let mut all: BTreeSet<String> =
        everything(&shelf.root).iter().map(|(same, at)| format!("{same} {}", count(at))).collect();
    all.extend(shelf.to_move()?.iter().map(|same| format!("moves {same}")));
    Ok(all)
}
