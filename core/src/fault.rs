use core::fmt;

macro_rules! faults {
    ($($name:ident => $message:literal, $detail:literal;)*) => {
        /// Everything that can be wrong with what a stranger sent, in words a person can use.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum Fault { $(#[doc = $detail] $name,)* }
        impl fmt::Display for Fault {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(match self { $(Fault::$name => $message,)* })
            }
        }
    };
}
faults! {
    Damaged => "damaged file", "The bytes don't add up.";
    NotAnArchive => "not a CBZ", "There is no ZIP in this file.";
    TooLong => "over 4 GB, which this version can't read", "The ZIP needs 64-bit offsets.";
    TooMany => "too many files inside", "More files than any comic has.";
    TooBig => "a file inside is too big", "One file is over the limit for a page.";
    Overlap => "files inside overlap", "Two files claim the same bytes, which is how a tiny file pretends to be enormous.";
    Locked => "locked with a password", "It needs a password.";
    Unreadable => "packed in a way this version can't read", "It was squeezed with something other than Deflate.";
    NotAPicture => "not a picture this version can read", "The bytes aren't a picture we know.";
    TooManyPixels => "too many pixels, left out", "The picture would fill a phone's memory.";
    NotSigned => "not signed by this publisher", "The signature is missing, broken, or somebody else's.";
    BadList => "signed, but not a list this version understands", "The signature is real, but what it covers breaks the format.";
    Changed => "it was changed on the way", "The bytes aren't the ones that were promised.";
    TwoVersions => "this publisher signed two different versions. Its key may be stolen", "One key signed two different things with the same number.";
    Older => "an old copy of this shelf. You've already seen a newer one", "We've already seen something newer from this key.";
    OldKey => "signed with a key they've since replaced. Somebody may have stolen it", "They've replaced the key this was signed with, so it may have been stolen.";
    Newer => "made for a newer Ferry than this one", "It's in a later version of the format.";
}
impl core::error::Error for Fault {}

/// The answer, or what was wrong.
pub type Sure<T> = Result<T, Fault>;
/// Goes on only if this is so.
pub(crate) const fn must(so: bool, or: Fault) -> Sure<()> {
    if so { Ok(()) } else { Err(or) }
}
