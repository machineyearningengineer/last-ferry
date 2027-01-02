//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.
use alloc::string::String;
use ferry_core::{Place, Print, PublicKey, list::List};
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
    Comment, "One person’s words about a release, for one community.",
    @list("comment", 24576, |self| self.valid())
    by: PublicKey => "The writer.",
    to: PublicKey => "The community. Nobody can replay it somewhere else.",
    number: u64 => "Goes up every time.",
    about: Print => "The release.",
    name: String => "Up to 40 characters. Names aren’t unique, so show part of the key too.",
    say: String => "Plain text, up to 2,000 characters.",
    page: Option<u64> [default] => "An older comment’s picture number, starting at 1. Leave out when sending place.",
    place: Option<Place> [default] => "Where in the release. Leave out for the whole release.",
    reply: Option<Print> [default] => "The comment it answers.",
    pass: Option<String> [default] => "A signed note from a website that knows this person.",
}

shape! {
    Response, "An upvote or the writer taking a comment back.",
    @list("response", 12288, |self| self.valid())
    by: PublicKey => "The reader responding.",
    to: PublicKey => "The community.",
    number: u64 => "Goes up every time.",
    about: Print => "The release.",
    comment: Print => "The comment being answered.",
    action: String => "vote or retract. Only the writer can retract.",
}

shape! {
    Decision, "One signed group policy or moderation decision in order.",
    @list("decision", 49152, |self| self.valid())
    by: PublicKey => "The owner or a delegated moderator.",
    to: PublicKey => "The group owner.",
    number: u64 => "One more than the previous decision, starting at 1.",
    previous: Option<Print> [default] => "The preceding decision ID, absent only for the first entry.",
    action: String => "rules, grant, revoke, ban, unban, trust, approve, hide or undo.",
    target: Option<String> [default] => "The writer key, comment ID or undone decision ID.",
    author: Option<PublicKey> [default] => "Writer of a comment being reviewed.",
    preset: Option<String> [default] => "quiet, normal or lively.",
    blocked: Option<String> [default] => "Up to 100 phrases, one per line.",
    pause: Option<u64> [default] => "1 pauses newcomers and 0 allows them.",
    off: Option<u64> [default] => "1 stops new comments and 0 allows them.",
    slow: Option<u64> [default] => "1 makes members wait between comments. Leave out otherwise.",
    when: Option<u64> [default] => "Seconds since 1970, as the signer’s clock had it. It never decides the order.",
    why: Option<String> [default] => "The reason in plain text, up to 200 characters. Everybody can read it.",
}

shape! {
    Note, "A report or an appeal, which only whoever keeps the community reads.",
    @list("note", 16384, |self| self.valid())
    by: PublicKey => "The member asking.",
    to: PublicKey => "The community.",
    number: u64 => "Goes up every time.",
    action: String => "report or appeal.",
    of: Print => "The comment reported, or the decision appealed.",
    say: String => "Plain text, up to 200 characters in a report and 500 in an appeal.",
}
