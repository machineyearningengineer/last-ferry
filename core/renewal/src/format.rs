//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.
use alloc::string::String;
use ferry_core::{Print, PublicKey, list::List};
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
    Build, "A new version of the Mac app, and what has to arrive.",
    @list("build", 32768, |self| self.valid())
    by: PublicKey => "Whoever makes Ferry. The app carries this key and believes no other.",
    channel: String => "edge or stable. It has to agree with the version.",
    version: String => "0.1.0 or 0.1.0-edge.202701011044.g24ce281. An app never takes an older one.",
    target: String => "The computer it’s for, such as macos-arm64.",
    bytes: u64 => "How long the ZIP is, up to 512 MB.",
    print: Print => "Fingerprint of the ZIP.",
    app: String => "What the app’s own signature covers, as Apple’s tools print it: 40 letters and digits, called its CDHash. It says which app this is long after the ZIP has gone.",
    notes: Option<String> [default] => "What changed, in up to 4,000 characters of plain text.",
}
