//! A newer app only takes over when its publisher says so, and one that won't start gives its place back.
#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use ferry_core::{Print, PublicKey, key::SecretKey, list};
use ferry_renewal::{Build, Channel, Journal, MOST_TRIES, No, Phase, Seen, Step, Version, Want, accept, newest};

fn v(text: &str) -> Version {
    Version::read(text).unwrap()
}

#[test]
fn versions_sort_the_way_the_installer_sorts_them() {
    let order = [
        "0.1.0-edge.202701011044.g24ce281",
        "0.1.0-edge.202701011045.g24ce281",
        "0.1.0",
        "0.1.1-edge.202601010000.g24ce281",
        "0.1.10",
        "0.2.0",
        "1.0.0",
    ];
    for (n, old) in order.iter().enumerate() {
        for (m, new) in order.iter().enumerate() {
            assert_eq!(v(new).replaces(&v(old)), m > n, "{new} after {old}");
        }
    }
    // Early builds only say the day, so nobody can know which of two from one day is newer.
    let (day, minute) = (v("0.1.0-edge.20270101.g1111111"), v("0.1.0-edge.202701011044.g2222222"));
    assert!(!day.replaces(&minute) && !minute.replaces(&day));
    assert!(v("0.1.0-edge.202701020000.g2222222").replaces(&day));
    for odd in [
        "",
        "0.1",
        "0.1.0.0",
        "0.1.0-dev",
        "v0.1.0",
        "0.1.0-edge.1.g24ce281",
        "0.1.0-edge.20270101.24ce281",
        "0.1.0-edge.20270101.gABCDEF0",
        "0.1.0-edge.2027010110441.g24ce281",
        "0.1.0/../x",
        "0.1.+1",
        "0.1.99999999999",
        "0.1.0\n",
        "01.1.0",
    ] {
        assert_eq!(Version::read(odd), None, "{odd:?}");
    }
}

#[test]
fn stable_never_means_edge_and_nothing_is_made_up() {
    let seen = |tag: &str, published: &str| Seen { tag: tag.into(), published: published.into() };
    let edge = [
        seen("v0.1.0-edge.202701010000.g1111111", "2027-01-01T00:00:00Z"),
        seen("v0.1.0-edge.202701020000.g2222222", "2027-01-02T00:00:00Z"),
        seen("nightly", "2027-02-02T00:00:00Z"),
    ];
    assert_eq!(newest(&edge, Channel::Stable), None);
    assert_eq!(newest(&edge, Channel::Edge), Some(1));
    let both = [&edge[..], &[seen("v0.1.0", "2026-01-01T00:00:00Z")]].concat();
    assert_eq!(newest(&both, Channel::Stable), Some(3));
    assert_eq!(newest(&both, Channel::Edge), Some(3));
}

const MINE: &str = "0.1.0-edge.202701010000.g1111111";
const NEXT: &str = "0.1.0-edge.202701020000.g2222222";

fn build(key: &SecretKey, version: &str) -> Build {
    let channel = if version.contains("edge") { "edge" } else { "stable" };
    Build {
        by: key.public(),
        channel: channel.into(),
        version: version.into(),
        target: "macos-arm64".into(),
        bytes: 5,
        print: Print::of(b"bytes"),
        app: "1a".repeat(20),
        notes: Some("Pages turn faster.\nFewer stumbles.".into()),
    }
}
fn want(key: PublicKey, channel: Channel) -> Want<'static> {
    Want { key: Some(key), mine: v(MINE), channel, target: "macos-arm64", failed: &[] }
}

#[test]
fn only_the_named_key_can_offer_a_newer_build_for_this_channel_and_computer() {
    let (key, other) = (SecretKey::from_bytes([[1; 32], [2; 32]]), SecretKey::from_bytes([[3; 32], [4; 32]]));
    let (mine, edge) = (key.public(), want(key.public(), Channel::Edge));
    let raw = |build: &Build, key| list::seal(build, key).unwrap();
    let good = raw(&build(&key, NEXT), &key);
    assert_eq!(accept(&good, &edge).unwrap().version, NEXT);
    // With no key there's nobody to believe.
    assert_eq!(accept(&good, &Want { key: None, ..edge.clone() }), Err(No::NoKey));
    assert_eq!(accept(&raw(&build(&other, NEXT), &other), &edge), Err(No::NotSigned));
    let mut bent = good.clone();
    let at = bent.iter().position(|b| *b == b'5').unwrap();
    bent[at] = b'6';
    assert_eq!(accept(&bent, &edge), Err(No::NotSigned));
    for end in [0, 1, good.len() / 2, good.len() - 1] {
        assert_eq!(accept(&good[..end], &edge), Err(No::NotSigned));
    }
    assert_eq!(accept(&good, &want(mine, Channel::Stable)), Err(No::Channel));
    assert_eq!(accept(&raw(&build(&key, "0.1.0"), &key), &want(mine, Channel::Stable)).unwrap().version, "0.1.0");
    for old in [MINE, "0.0.9", "0.1.0-edge.202612310000.g2222222"] {
        assert_eq!(accept(&raw(&build(&key, old), &key), &edge), Err(No::NotNewer), "{old}");
    }
    let phone = Build { target: "ios-arm64".into(), ..build(&key, NEXT) };
    assert_eq!(accept(&raw(&phone, &key), &edge), Err(No::Target));
    let failed = [NEXT.to_string()];
    assert_eq!(accept(&good, &Want { failed: &failed, ..edge }), Err(No::Failed));
}

#[test]
fn a_build_that_contradicts_itself_is_never_signed_or_read() {
    let key = SecretKey::from_bytes([[1; 32], [2; 32]]);
    let fine = build(&key, NEXT);
    assert!(list::seal(&fine, &key).is_ok());
    for bad in [
        Build { channel: "stable".into(), ..fine.clone() },
        Build { channel: "beta".into(), ..fine.clone() },
        Build { version: "0.1.0-dev".into(), ..fine.clone() },
        Build { bytes: 0, ..fine.clone() },
        Build { bytes: u64::MAX, ..fine.clone() },
        Build { target: String::new(), ..fine.clone() },
        Build { app: String::new(), ..fine.clone() },
        Build { app: "1a".repeat(21), ..fine.clone() },
        Build { app: "1A".repeat(20), ..fine.clone() },
        Build { app: "1g".repeat(20), ..fine.clone() },
        Build { notes: Some("x".repeat(4001)), ..fine.clone() },
        Build { notes: Some("\u{1b}[31m".into()), ..fine.clone() },
    ] {
        assert!(list::seal(&bad, &key).is_err(), "{bad:?}");
    }
}

fn journal(phase: Phase, tries: u8) -> Journal {
    let mut j = Journal::new(["a", MINE], ["b", NEXT], vec![]);
    (j.phase, j.tries) = (phase, tries);
    j
}

#[test]
fn what_happens_next_depends_only_on_what_is_there() {
    use Phase::*;
    let old = (Some("a"), Some("b"));
    let new = (Some("b"), Some("a"));
    for (phase, tries, (at, beside), step) in [
        (Staged, 0, old, Step::Begin),
        (Swapping, 0, old, Step::Exchange),
        (Swapping, 0, new, Step::Try),
        (Trying, 0, new, Step::Try),
        (Trying, MOST_TRIES, new, Step::GoBack),
        // It was put back, and the disk was too full to write that down.
        (Trying, 1, old, Step::Returned),
        (Returning, MOST_TRIES, new, Step::Exchange),
        (Returning, MOST_TRIES, old, Step::Returned),
        (Good, 1, new, Step::Rest),
        (Returned, 2, old, Step::Rest),
    ] {
        assert_eq!(journal(phase, tries).next(at, beside), step, "{phase:?} {tries}");
    }
    // Somebody put another Ferry there, or threw the spare one out. Theirs is never replaced.
    for phase in [Staged, Swapping, Trying, Returning] {
        for (at, beside) in [(Some("c"), Some("b")), (Some("c"), Some("a")), (None, Some("a")), (None, None)] {
            assert_eq!(journal(phase, MOST_TRIES).next(at, beside), Step::Forget, "{phase:?}");
        }
    }
    assert_eq!(journal(Trying, MOST_TRIES).next(Some("b"), None), Step::Forget);
}

/// Everything that outlives a killed helper.
#[derive(Clone, Debug)]
struct Disk {
    at: &'static str,
    beside: &'static str,
    journal: Journal,
}
/// One helper, killed after this many writes. Says whether it got to the end.
fn run(disk: &mut Disk, starts: bool, mut left: usize, launched: &mut u8) -> bool {
    let mut j = disk.journal.clone();
    loop {
        let step = j.next(Some(disk.at), Some(disk.beside));
        if matches!(step, Step::Rest | Step::Forget) {
            return true;
        }
        if left == 0 {
            return false;
        }
        left -= 1;
        if step == Step::Exchange {
            (disk.at, disk.beside) = (disk.beside, disk.at);
            if left == 0 {
                return false;
            }
            left -= 1;
        }
        j.took(step);
        disk.journal = j.clone();
        if step == Step::Try {
            if left == 0 {
                return false;
            }
            *launched += 1;
            if starts {
                j.started();
                disk.journal = j.clone();
            }
        }
    }
}

#[test]
fn killed_at_any_two_steps_it_still_ends_with_one_that_works() {
    for starts in [true, false] {
        for first in 0..14 {
            for second in 0..14 {
                let mut disk = Disk { at: "a", beside: "b", journal: journal(Phase::Staged, 0) };
                let mut launched = 0;
                for left in [first, second, 99] {
                    let over = run(&mut disk, starts, left, &mut launched);
                    assert!(left < 99 || over);
                    assert_ne!(disk.at, disk.beside);
                }
                assert!(launched <= MOST_TRIES, "{launched} tries");
                // Every try may have been cut short before it opened anything. Then going back is right too.
                let (at, phase) = if launched > 0 && starts { ("b", Phase::Good) } else { ("a", Phase::Returned) };
                assert_eq!((disk.at, disk.journal.phase), (at, phase), "{starts} {first} {second}");
                let failed = disk.journal.failed.iter().any(|one| one == NEXT);
                assert_eq!(failed, at == "a");
            }
        }
    }
}

#[test]
fn quitting_early_never_uses_up_a_try() {
    let mut j = journal(Phase::Trying, 0);
    for _ in 0..9 {
        assert_eq!(j.next(Some("b"), Some("a")), Step::Try);
        j.took(Step::Try);
        j.quit();
    }
    assert_eq!((j.phase, j.tries), (Phase::Trying, 0));
    // Once it's being taken back, or is over, quitting changes nothing.
    for phase in [Phase::Staged, Phase::Swapping, Phase::Good, Phase::Returning, Phase::Returned] {
        let mut j = journal(phase, MOST_TRIES);
        j.quit();
        assert_eq!(j, journal(phase, MOST_TRIES));
    }
}
#[test]
fn with_no_good_one_left_it_stops_and_never_says_the_old_one_is_back() {
    let mut j = journal(Phase::Trying, MOST_TRIES);
    j.took(Step::GoBack);
    j.took(Step::Forget);
    assert_eq!((j.next(Some("b"), Some("a")), j.news()), (Step::Rest, None));
    assert_eq!(j.failed, [NEXT]);
}

#[test]
fn it_is_said_once_and_what_failed_is_remembered() {
    let mut j = journal(Phase::Returning, MOST_TRIES);
    j.failed = (0..40).map(|n| format!("0.0.{n}")).collect();
    j.took(Step::Returned);
    assert_eq!(j.news(), Some(NEXT));
    j.told = true;
    assert_eq!(j.news(), None);
    assert!(j.failed.len() <= 16 && j.failed.contains(&NEXT.to_string()));
    let raw = j.write().unwrap();
    assert_eq!(Journal::read(&raw), Some(j.clone()));
    for bad in [&raw[..raw.len() - 1], b"{}", b"", &[b' '; 70_000]] {
        assert_eq!(Journal::read(bad), None);
    }
    // One from a later Ferry isn't guessed at.
    let later = String::from_utf8(raw).unwrap().replace("\"v\":1", "\"v\":2");
    assert_eq!(Journal::read(later.as_bytes()), None);
}
