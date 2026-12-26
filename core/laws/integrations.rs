//! A provider can narrow a grant. It can never broaden one.
use ferry_integrations::{allows, authorized, compatible, preview};

#[test]
fn an_effect_requires_every_grant_and_a_known_profile() {
    for (profile, effect) in [("opds:kavita-atom:0", "page.read"), ("history:mihon:0", "history.apply")] {
        for mask in 0..16 {
            assert_eq!(
                authorized(profile, effect, mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0),
                mask == 15
            );
        }
        assert!(!authorized(profile, "unknown", true, true, true, true));
        assert!(!authorized("unknown", effect, true, true, true, true));
        assert!(!allows(profile, "share"));
        assert!(!preview(profile, "progress.write"));
    }
    assert!(preview("opds:kavita-atom:0", "catalogue.read"));
    assert!(preview("history:mihon:0", "history.read"));
    assert!(!preview("history:mihon:0", "history.apply"));
    assert!(!preview("opds:kavita-atom:0", "library.keep"));
}
#[test]
fn major_changes_and_unrecognised_requirements_need_review() {
    assert!(compatible("history:mihon:0", 0, &["history.apply"]));
    assert!(!compatible("history:mihon:0", 1, &["history.apply"]));
    assert!(!compatible("history:mihon:0", 0, &["page.read"]));
    assert!(!compatible("unknown", 0, &[]));
}
