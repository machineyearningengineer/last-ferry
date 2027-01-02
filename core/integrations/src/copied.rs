//! Where a copy of somebody else's book goes. Nobody starts sharing one without choosing to.

/// A folder that already has the name, as it is now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Folder {
    /// A chapter can go in it. A single file with this name can't hold another.
    pub opens: bool,
    /// Only you see it.
    pub private: bool,
    /// What's in it came from the same publisher.
    pub theirs: bool,
    /// It was made for something that came from somebody else. One of your own never fills up with other people's.
    pub copied: bool,
}
/// What to do with the copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Start {
    /// It goes in this folder, and is seen by whoever sees that.
    Join(usize),
    /// A new folder, private from the first moment.
    Alone,
    /// Something else has that name, so it needs another one.
    Beside,
}

/// A copy is only shared if you share that publisher's chapters of the series already.
pub fn start(folders: &[Folder]) -> Start {
    let first = |fits: fn(&Folder) -> bool| folders.iter().position(|one| one.opens && fits(one));
    let own = first(|one| one.private && one.theirs).or_else(|| first(|one| one.theirs));
    match own.or_else(|| first(|one| one.private && one.copied)) {
        Some(n) => Start::Join(n),
        None if folders.is_empty() => Start::Alone,
        None => Start::Beside,
    }
}
