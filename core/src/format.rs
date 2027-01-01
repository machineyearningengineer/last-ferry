//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.
use crate::{Kind, Print, PublicKey, list::List};
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

macro_rules! shape {
    ($name:ident $(+ $extra:ident)*, $doc:literal, $(@list($kind:literal, $most:literal $(, |$this:ident| $check:expr)?))?
        $($(#[$attr:meta])* $field:ident: $ty:ty $([$default:ident])? => $what:literal,)*) => {
        #[doc = $doc]
        #[derive(Clone, PartialEq, Debug, Serialize, Deserialize $(, $extra)*)]
        pub struct $name {
            $(#[doc = $what]
            $(#[$attr])*
            $(#[serde($default, skip_serializing_if = "Option::is_none")])?
            pub $field: $ty,)*
        }
        $(impl List for $name {
            const KIND: &'static str = $kind;
            const MOST: u64 = $most;
            fn by(&self) -> PublicKey { self.by }
            $(fn sound(&$this) -> bool { $check })?
        })?
    };
}

shape! {
    Latest, "The newest thing this key has signed. The only file in Ferry that ever changes.",
    @list("latest", 8192)
    by: PublicKey => "Whoever signed it.",
    number: u64 => "Only goes up. A lower one is ignored.",
    list: Print => "Fingerprint of the newest list: a shelf, or one release.",
    shelf: Option<Print> [default] => "Stable random identifier of this shelf under the signing key. Omitted on older shelves and single releases.",
}

shape! {
    Line, "A ferry proves that it's the one on the other end of this private line.",
    @list("line", 8192)
    by: PublicKey => "The ferry.",
    line: Print => "Fingerprint of a secret only the two ends of this line know.",
}

shape! {
    Release, "The files of one release, in order.",
    @list("release", 4194304, |self| (1..=5000).contains(&self.files.len())
            && self.files.iter().all(File::sound)
            && crate::kind::things(&self.files).is_some())
    by: PublicKey => "The publisher.",
    title: String => "What people see.",
    number: u64 => "Which version this is. The first is 1, and it goes up when it’s published again.",
    replaces: Option<Print> [default] => "This is a fix. The first release of the same thing, by the same key. A reader opens the one with the highest number.",
    note: Option<String> [default] => "What was fixed, in a few words.",
    was: Option<Item> [default] => "Somebody else’s release that this was changed from. Only the word of whoever signed this.",
    docks: Vec<String> => "Other places to look. Only HTTPS addresses are followed.",
    files: Vec<File> => "In order. A run of pieces has to add up to what its first one says.",
    about: Option<About> [default] => "What it is, in the publisher’s words.",
}

shape! {
    About + Default, "What a release is. It’s only ever used to find and show things.",
    chapter: Option<String> [default] => "Which one it is: “10.5”.",
    volume: Option<u64> [default] => "Which volume it’s in.",
    name: Option<String> [default] => "A chapter’s own name, if it has one.",
    maker: Option<String> [default] => "Whoever translated it.",
    lang: Option<String> [default] => "The language it’s in: “en” or “pt-BR”.",
    way: Option<String> [default] => "“rtl” if it reads from right to left.",
    date: Option<String> [default] => "When it came out: 2026, 2026-12 or 2026-12-22.",
    blurb: Option<String> [default] => "What it’s about.",
    also: Option<Vec<String>> [default] => "Other names for the series.",
    people: Option<Vec<String>> [default] => "Who made it.",
    tags: Option<Vec<String>> [default] => "What kind of thing it is, and who’s in it.",
}

shape! {
    File, "One file in a release, or one piece of a long one.",
    print: Print => "Its SHA-256, and its file name under f/.",
    #[serde(rename = "type")]
    kind: Kind => "What kind of file it is, such as image/webp: small letters, one slash, up to 100 characters. A reader says so if it can’t open one.",
    bytes: u64 => "Exact size. A dock that sends more is cut off.",
    wide: Option<u64> [default] => "Pixels across, so a reader can leave the right space before it arrives.",
    tall: Option<u64> [default] => "Pixels down.",
    alt: Option<String> [default] => "Description for people who can’t see it.",
    whole: Option<Whole> [default] => "This is the first piece of a file over 64 MB. The rest come straight after it, and none of them says this.",
}
impl File {
    fn sound(&self) -> bool {
        (1..=67108864).contains(&self.bytes)
    }
}

shape! {
    Whole, "What the pieces make together. Every piece is 16 MB, except the last, and they all say the same type.",
    print: Print => "SHA-256 of all of it.",
    bytes: u64 => "How long all of it is. The pieces add up to exactly this.",
}

shape! {
    Library, "A list of works somebody keeps or publishes.",
    @list("library", 16777216, |self| self.parts.as_ref().is_none_or(|it| (1..=4096).contains(&it.len())))
    by: PublicKey => "Whoever owns the shelf.",
    name: String => "What people see.",
    number: u64 => "Goes up with every change.",
    items: Vec<Item> => "In the owner’s order. Never sorted by label.",
    parts: Option<Vec<Print>> [default] => "The rest of a long shelf, in order. Each one is a bare list of entries, under f/.",
    about: Option<String> [default] => "One line from the owner about themselves. Only their word. A reader shows the first 300 characters.",
    links: Option<Vec<String>> [default] => "Where else to find the owner. Only their word. A reader shows the first five HTTPS addresses in full, and opens none by itself.",
}

shape! {
    Item, "One release on a shelf. Only from and release are proof. The rest is for display.",
    from: PublicKey => "The original publisher, not the shelf’s owner.",
    release: Print => "Which release.",
    title: Option<String> [default] => "Shown before the release is fetched.",
    series: Option<String> [default] => "Groups chapters together.",
    label: Option<String> [default] => "“10.5” or “Extra”.",
    date: Option<String> [default] => "For people. Decides nothing.",
    docks: Option<Vec<String>> [default] => "Other places to look.",
}

shape! {
    Place, "One file, optionally with a page, seconds or all three text fields. Up to 500 bytes as compact JSON.",
    file: u64 => "From 1 to 5000 in reading order, counting a run of pieces once.",
    page: Option<u64> [default] => "Page within a document, starting at 1.",
    seconds: Option<u64> [default] => "Whole seconds from the start of a recording.",
    part: Option<String> [default] => "Relative name of the file inside the book.",
    characters: Option<u64> [default] => "Unicode scalar values before the words in that part’s plain text.",
    words: Option<String> [default] => "A short quotation starting there, to find the place again if the text moves.",
}
