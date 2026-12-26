//! Decisions for a future relay. No discovery, shelf authority, storage or network I/O.

/// Which helpers may carry a request for this reader.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    /// Prefer an available friend, then consider an eligible stranger.
    #[default]
    Fast,
    /// Wait for a friend if necessary. Never pass traffic for strangers.
    FriendsOnly,
}

/// The prospective helper’s answer to passing traffic for strangers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Consent {
    /// No answer yet. This grants nothing.
    #[default]
    Unasked,
    /// The person declined or withdrew permission.
    No,
    /// The person agreed after seeing the consequences.
    Yes,
}

/// The result of the stranger-consent check alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// No permission and no prompt.
    Refuse,
    /// Explain address visibility and traffic attribution. Wait for a decision.
    Ask,
    /// Consent is present. Other transport requirements still apply.
    Eligible,
}

/// Check the helper’s current mode and latest answer before passing anything.
/// Neither carrying sealed pieces nor opening a shelf supplies this permission.
pub fn strangers(mode: Mode, answer: Consent) -> Decision {
    match (mode, answer) {
        (Mode::FriendsOnly, _) | (_, Consent::No) => Decision::Refuse,
        (Mode::Fast, Consent::Unasked) => Decision::Ask,
        (Mode::Fast, Consent::Yes) => Decision::Eligible,
    }
}

/// An authenticated invitation relationship, viewed from the prospective helper.
/// The caller must use a distinct, non-secret identity per invitation and pair of endpoints.
#[derive(Debug, Eq, PartialEq)]
pub enum Invitation<Id> {
    /// The helper invited the reader.
    Issued(Id),
    /// The reader invited the helper.
    Received(Id),
}

/// The two choices must still refer to the same live invitation. Check them again
/// on every use. Revocation on either side removes that side’s choice. A closed
/// invitation, a public shelf, an unverified link or a paired device supplies no live invitation.
pub fn friend<Id: Eq>(
    live: Option<&Invitation<Id>>,
    reader_request: Option<&Invitation<Id>>,
    helper_approval: Option<&Invitation<Id>>,
) -> bool {
    live.is_some() && live == reader_request && live == helper_approval
}

/// The next step for a reader seeking cargo.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    /// Use a consenting friend.
    Friend,
    /// Use a consenting stranger.
    Stranger,
    /// No permitted route is available.
    Wait,
}

/// Only count available candidates that already passed their own consent checks.
pub fn route(mode: Mode, friend_ready: bool, stranger_ready: bool) -> Route {
    match (mode, friend_ready, stranger_ready) {
        (_, true, _) => Route::Friend,
        (Mode::Fast, false, true) => Route::Stranger,
        _ => Route::Wait,
    }
}
