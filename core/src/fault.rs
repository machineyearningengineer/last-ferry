use core::fmt;

/// Everything that can be wrong with what a stranger sent, in words a person can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// The bytes don't add up.
    Damaged,
    /// There is no ZIP in this file.
    NotAnArchive,
    /// The ZIP needs 64-bit offsets.
    TooLong,
    /// More files than any comic has.
    TooMany,
    /// One file is over the limit for a page.
    TooBig,
    /// Two files claim the same bytes, which is how a tiny file pretends to be enormous.
    Overlap,
    /// It needs a password.
    Locked,
    /// It was squeezed with something other than Deflate.
    Unreadable,
    /// The bytes aren't a picture we know.
    NotAPicture,
    /// The picture would fill a phone's memory.
    TooManyPixels,
    /// The signature is missing, broken, or somebody else's.
    NotSigned,
    /// The signature is real, but what it covers breaks the format.
    BadList,
    /// The bytes aren't the ones that were promised.
    Changed,
    /// One key signed two different things with the same number.
    TwoVersions,
    /// We've already seen something newer from this key.
    Older,
    /// They've replaced the key this was signed with, so it may have been stolen.
    OldKey,
    /// It's in a later version of the format.
    Newer,
}

/// The answer, or what was wrong.
pub type Sure<T> = Result<T, Fault>;
/// Goes on only if this is so.
pub(crate) const fn must(so: bool, or: Fault) -> Sure<()> {
    if so { Ok(()) } else { Err(or) }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Fault::Damaged => "damaged file",
            Fault::NotAnArchive => "not a CBZ",
            Fault::TooLong => "over 4 GB, which this version can't read",
            Fault::TooMany => "too many files inside",
            Fault::TooBig => "a file inside is too big",
            Fault::Overlap => "files inside overlap",
            Fault::Locked => "locked with a password",
            Fault::Unreadable => "packed in a way this version can't read",
            Fault::NotAPicture => "not a picture this version can read",
            Fault::TooManyPixels => "too many pixels, left out",
            Fault::NotSigned => "not signed by this publisher",
            Fault::BadList => "signed, but not a list this version understands",
            Fault::Changed => "it was changed on the way",
            Fault::TwoVersions => "this publisher signed two different versions. Its key may be stolen",
            Fault::Older => "an old copy of this shelf. You've already seen a newer one",
            Fault::OldKey => "signed with a key they've since replaced. Somebody may have stolen it",
            Fault::Newer => "made for a newer Ferry than this one",
        })
    }
}
impl core::error::Error for Fault {}
