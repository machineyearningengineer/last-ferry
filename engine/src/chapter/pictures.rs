//! What the name of a picture says about it.

/// Whether a picture's file says it's a cover. Only its own name counts, not the folders it's in.
pub(crate) fn cover(name: &str) -> bool {
    words(name).any(|word| word == "cover")
}
/// The same, for a picture that's beside the chapters. Many programs keep a series' cover under one of these names.
pub(crate) fn jacket(name: &str) -> bool {
    cover(name) || words(name).eq(["folder"]) || words(name).eq(["poster"])
}
fn words(name: &str) -> impl Iterator<Item = String> {
    let file = name.rsplit('/').next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_lowercase();
    let words: Vec<String> = stem.split(|c: char| !c.is_alphabetic()).map(str::to_string).collect();
    words.into_iter().filter(|word| !word.is_empty())
}
