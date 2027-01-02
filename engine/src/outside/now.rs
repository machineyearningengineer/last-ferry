//! Whether other homes can get in, in words, with the one thing to do when they can't.

/// How it's going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Now {
    Off,
    /// It's on, and nobody is sharing this shelf.
    Idle,
    Looking,
    Router,
    Helper,
    /// No router here answers, or it won't do it.
    Shut,
    /// The router is behind another one, often the internet company's.
    Second,
    HelperAway,
    HelperFull,
    /// Whoever answered isn't the helper, or the link has ended.
    HelperNo,
}
const ASK: &str = "Ask someone you trust, whose computer is always on and can be reached from other homes, to run `ferry helper`. Then `ferry outside --helper 'THEIR LINK' FOLDER`";
impl Now {
    pub(super) const ALL: [Now; 10] = [
        Now::Off,
        Now::Idle,
        Now::Looking,
        Now::Router,
        Now::Helper,
        Now::Shut,
        Now::Second,
        Now::HelperAway,
        Now::HelperFull,
        Now::HelperNo,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Now::Off => "off",
            Now::Idle => "idle",
            Now::Looking => "looking",
            Now::Router => "router",
            Now::Helper => "helper",
            Now::Shut => "shut",
            Now::Second => "second",
            Now::HelperAway => "helper-away",
            Now::HelperFull => "helper-full",
            Now::HelperNo => "helper-no",
        }
    }
    pub(super) fn open(self) -> bool {
        matches!(self, Now::Router | Now::Helper)
    }
    /// What's so, and the one thing to do about it.
    pub(super) fn says(self) -> (&'static str, &'static str) {
        match self {
            Now::Off => (
                "Only your own network can reach this shelf",
                "`ferry outside FOLDER` lets in people you've invited from other homes",
            ),
            Now::Idle => (
                "Nobody can come in, because this shelf isn't being shared",
                "Leave `ferry share --network FOLDER` running",
            ),
            Now::Looking => ("Looking for a way in from outside", "Ask again in a moment with `ferry guests FOLDER`"),
            Now::Router => (
                "Your router lets in people you've invited from other homes",
                "If someone still can't reach you, use a helper",
            ),
            Now::Helper => (
                "People you've invited can come in from other homes, through your helper. It can't see what it passes on",
                "",
            ),
            Now::Shut => ("Other homes can't reach you. Your router didn't open a way in", ASK),
            Now::Second => ("Other homes can't reach you. Your router is behind another one", ASK),
            Now::HelperAway => {
                ("Other homes can't reach you. Your helper isn't answering", "Ask whoever runs it to start it again")
            }
            Now::HelperFull => (
                "Other homes can't reach you. Your helper has no place left",
                "Ask whoever runs it to make room with --homes",
            ),
            Now::HelperNo => (
                "Other homes can't reach you. Your helper's link has ended, or something else answered",
                "Ask whoever runs it for a new link",
            ),
        }
    }
}
