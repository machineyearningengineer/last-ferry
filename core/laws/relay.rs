//! Exercise the complete decision tables with synthetic invitation identities.
use ferry_integrations::relay::{Consent, Decision, Invitation, Mode, Route, friend, route, strangers};

#[test]
fn asking_is_not_permission_and_refusal_does_not_reprompt() {
    assert_eq!(Mode::default(), Mode::Fast);
    assert_eq!(strangers(Mode::default(), Consent::default()), Decision::Ask);
    for (answer, expected) in
        [(Consent::Unasked, Decision::Ask), (Consent::No, Decision::Refuse), (Consent::Yes, Decision::Eligible)]
    {
        assert_eq!(strangers(Mode::Fast, answer), expected);
        assert_eq!(strangers(Mode::FriendsOnly, answer), Decision::Refuse);
    }
    let answers = [Consent::Unasked, Consent::Yes, Consent::No, Consent::No];
    assert_eq!(
        answers.map(|a| strangers(Mode::Fast, a)),
        [Decision::Ask, Decision::Eligible, Decision::Refuse, Decision::Refuse]
    );
}

#[test]
fn both_sides_choose_the_same_live_invitation_and_either_can_stop() {
    use Invitation::{Issued, Received};
    // Reissuing the same name creates a different invitation. Opposite directions are distinct too.
    let options = [None, Some(Issued(1)), Some(Issued(2)), Some(Received(1)), Some(Received(2))];
    for (i, live) in options.iter().enumerate() {
        for (j, requested) in options.iter().enumerate() {
            for (k, granted) in options.iter().enumerate() {
                let eligible = friend(live.as_ref(), requested.as_ref(), granted.as_ref());
                assert_eq!(eligible, matches!((i, j, k), (1, 1, 1) | (2, 2, 2) | (3, 3, 3) | (4, 4, 4)));
            }
        }
    }
}

#[test]
fn only_available_approved_helpers_are_routes() {
    let invite = Invitation::Received(7);
    let live = Some(&invite);
    let approved = friend(live, live, live);
    let ended = friend(None, live, live);
    let declined = strangers(Mode::Fast, Consent::No) == Decision::Eligible;
    let stranger = strangers(Mode::Fast, Consent::Yes) == Decision::Eligible;
    for mode in [Mode::Fast, Mode::FriendsOnly] {
        assert_eq!(route(mode, approved, stranger), Route::Friend);
        assert_eq!(route(mode, approved, declined), Route::Friend);
        assert_eq!(route(mode, ended, declined), Route::Wait);
    }
    assert_eq!(route(Mode::Fast, ended, stranger), Route::Stranger);
    assert_eq!(route(Mode::FriendsOnly, ended, stranger), Route::Wait);
}
