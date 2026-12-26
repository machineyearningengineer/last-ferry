//! A pretend network that runs the real core. The test chooses all that goes wrong, so any failure can be played again.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used
)] // a crash in a test is a failed test
use ferry_core::{
    Crowd, Have, Print,
    crowd::{EACH, HANDS, Next, Said, Went},
};
use proptest::{collection::vec, prelude::*};
use std::collections::BTreeSet;
mod quiet;
/// How often everybody is asked again what they have.
const LOOK: u64 = 5000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Sends what it has.
    Honest,
    /// Says it has everything, and sends something else.
    Liar,
    /// Says it has everything, and has nothing.
    Boaster,
    /// Sends one byte at a time and hangs up.
    Trickler,
}
#[derive(Clone, Debug)]
struct Ferry {
    kind: Kind,
    /// It showed us a shelf with this release on it.
    listed: bool,
    has: Vec<bool>,
    /// A dock of plain files can't say what it has.
    plain: bool,
    /// Milliseconds for each page.
    slow: u64,
    /// It's reachable between these two moments.
    awake: (u64, u64),
    /// Its line drops after this many bytes, the first few times. Nothing at all twice at most.
    drops: Vec<usize>,
    /// It's full until then, and after that it has this many places.
    room: (u64, usize),
}
const PAGE: usize = 8;
fn page(n: usize) -> Vec<u8> {
    let mut b = vec![7; PAGE];
    b[..8].copy_from_slice(&(n as u64 + 1).to_le_bytes());
    b
}

struct Job {
    page: usize,
    who: usize,
    began: u64,
    ends: u64,
    inside: bool,
}
#[derive(Debug, PartialEq)]
enum End {
    Whole,
    /// These never came.
    Stuck(BTreeSet<usize>),
}
struct Played {
    end: End,
    time: u64,
    /// How many times each ferry was asked for a page.
    asked: Vec<usize>,
    first: Option<usize>,
}

/// Copies one release from all of them, the way the engine does.
fn play(pages: usize, ferries: &mut [Ferry], reading: Option<usize>) -> Played {
    let prints: Vec<Print> = (0..pages).map(|n| Print::of(&page(n))).collect();
    let (mut crowd, mut parts, mut kept) =
        (Crowd::new(pages, Have::none(pages), 7), vec![vec![]; pages], BTreeSet::new());
    let ids: Vec<usize> = ferries.iter().map(|f| crowd.join(f.listed)).collect();
    let mut jobs: Vec<Job> = vec![];
    let (mut now, mut looked, mut first) = (0, None, None);
    let mut asked = vec![0; ferries.len()];
    for _ in 0..200_000 {
        if looked.is_none_or(|at| now >= at + LOOK) {
            looked = Some(now);
            for (f, id) in ferries.iter().zip(&ids) {
                let mut have = Have::none(pages);
                (0..pages).filter(|n| f.kind != Kind::Honest || f.has[*n]).for_each(|n| have.add(n));
                crowd.says(
                    *id,
                    match () {
                        () if now < f.awake.0 || now >= f.awake.1 => Said::Gone,
                        () if f.plain => Said::Unsure,
                        () => Said::Has(have),
                    },
                );
            }
        }
        while jobs.len() < HANDS {
            match crowd.next(now, reading) {
                Next::Ask { page, who } => {
                    let f = &ferries[who];
                    assert!(f.listed, "somebody who never listed it was asked, so now they know you want it");
                    assert!(!jobs.iter().any(|j| j.page == page), "one page was asked for twice at once");
                    assert!(!kept.contains(&page), "a page that's here was asked for again");
                    assert!(jobs.iter().filter(|j| j.who == who).count() < EACH, "one ferry was asked for too much");
                    assert!(f.kind != Kind::Honest || f.plain || f.has[page], "asked for a page it said it hasn't got");
                    assert!(!crowd.over(who), "somebody who's over was asked");
                    first = first.or(Some(page));
                    asked[who] += 1;
                    let inside = jobs.iter().filter(|j| j.who == who && j.inside).count() < f.room.1;
                    jobs.push(Job { page, who, began: now, ends: now + f.slow, inside });
                }
                Next::Wait => break,
                Next::Done if jobs.is_empty() => {
                    assert_eq!(kept.len(), pages, "it said it was done and it wasn't");
                    return Played { end: End::Whole, time: now, asked, first };
                }
                Next::Stuck => {
                    assert!(jobs.is_empty(), "it gave up while something was still on its way");
                    let left = (0..pages).filter(|n| !kept.contains(n)).collect();
                    return Played { end: End::Stuck(left), time: now, asked, first };
                }
                Next::Done => break,
            }
        }
        // Straight to the next thing that happens.
        now = jobs.iter().map(|j| j.ends).min().unwrap_or(u64::MAX).min(now + 100).max(now + 1);
        for Job { page: n, who, began, ends, inside } in jobs.extract_if(.., |j| j.ends <= now).collect::<Vec<_>>() {
            let (f, part) = (&mut ferries[who], &mut parts[n]);
            let pace = (ends - began) * 1000 / 8;
            let went = match f.kind {
                _ if ends < f.awake.0 || ends >= f.awake.1 => Went::Away,
                _ if ends < f.room.0 || !inside => Went::Full,
                Kind::Boaster => Went::Missing,
                Kind::Honest if !f.has[n] => Went::Missing,
                Kind::Trickler if part.len() + 1 < PAGE => {
                    part.push(0xee);
                    Went::Part(1_000_000_000)
                }
                Kind::Honest if !f.drops.is_empty() => match f.drops.remove(0) {
                    0 => Went::Nothing,
                    some => {
                        let upto = (part.len() + some).min(PAGE - 1).max(part.len());
                        part.extend_from_slice(&page(n)[part.len()..upto]);
                        Went::Part(pace)
                    }
                },
                _ => {
                    let real = if f.kind == Kind::Honest { page(n) } else { vec![0xbad_u32 as u8; PAGE] };
                    let mixed = !part.is_empty();
                    part.extend_from_slice(&real[part.len()..]);
                    // Two people's halves that don't fit prove nothing about either, so this one sends it all again.
                    if Print::of(part) != prints[n] && mixed {
                        part.clone_from(&real);
                    }
                    if Print::of(part) == prints[n] {
                        kept.insert(n);
                        Went::Sent(pace)
                    } else {
                        part.clear();
                        Went::Changed
                    }
                }
            };
            crowd.went(now, n, who, went);
        }
    }
    panic!("it never ended")
}

fn ferry(pages: usize) -> impl Strategy<Value = Ferry> {
    let kind = prop_oneof![6 => Just(Kind::Honest), 1 => Just(Kind::Liar), 1 => Just(Kind::Boaster), 1 => Just(Kind::Trickler)];
    let awake = prop_oneof![3 => Just((0, u64::MAX)), 1 => (0..3000u64).prop_map(|to| (0, to)), 1 => (0..9000u64).prop_map(|from| (from, u64::MAX))];
    let drops = (vec(1..8usize, 0..12), 0..3usize).prop_map(|(mut some, none)| {
        some.extend(vec![0; none]);
        some
    });
    let room = (prop_oneof![3 => Just(0), 1 => 0..40_000u64], 1..=EACH);
    let some = (kind, vec(any::<bool>(), pages), any::<bool>(), 1..400u64, awake, drops, room).prop_map(
        |(kind, has, plain, slow, awake, drops, room)| Ferry { kind, has, plain, awake, drops, room, ..ready(0, slow) },
    );
    (prop::bool::weighted(0.8), some).prop_map(|(listed, some)| Ferry { listed, ..some })
}
/// Pages that somebody honest has, who listed them and is there from beginning to end.
fn sure(pages: usize, ferries: &[Ferry]) -> BTreeSet<usize> {
    let stays = |f: &&Ferry| f.kind == Kind::Honest && f.listed && f.awake == (0, u64::MAX);
    (0..pages).filter(|n| ferries.iter().filter(stays).any(|f| f.has[*n])).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]
    /// Whatever everybody else does, a page that one honest ferry keeps always arrives, and it always ends.
    #[test]
    fn whatever_one_honest_ferry_has_arrives((pages, mut ferries) in (1..40usize).prop_flat_map(|n| (Just(n), vec(ferry(n), 1..8)))) {
        let sure = sure(pages, &ferries);
        if let End::Stuck(left) = play(pages, &mut ferries, None).end {
            prop_assert!(left.is_disjoint(&sure), "{:?} never came, and somebody had them", left.intersection(&sure));
        }
    }
    /// The page you're looking at is the first one asked for.
    #[test]
    fn the_page_you_are_reading_comes_first(pages in 1..40usize, at in 0..40usize) {
        let at = at.min(pages - 1);
        let mut all = [ready(pages, 10), ready(pages, 20)];
        prop_assert_eq!(play(pages, &mut all, Some(at)).first, Some(at));
    }
}
fn ready(pages: usize, slow: u64) -> Ferry {
    Ferry {
        kind: Kind::Honest,
        listed: true,
        has: vec![true; pages],
        plain: false,
        slow,
        awake: (0, u64::MAX),
        drops: vec![],
        room: (0, EACH),
    }
}

#[test]
fn sixty_ferries_and_most_of_them_are_trouble() {
    let mut all: Vec<Ferry> = (0..60)
        .map(|n| {
            let kind = [Kind::Honest, Kind::Liar, Kind::Boaster, Kind::Trickler][n % 4];
            let has = (0..200).map(|p| p % 15 == n / 4).collect();
            Ferry { kind, has, slow: 5 + n as u64, ..ready(200, 1) }
        })
        .collect();
    let played = play(200, &mut all, None);
    assert_eq!(played.end, End::Whole);
    let wrong: usize = (0..60).filter(|n| n % 4 == 1).map(|n| played.asked[n]).sum();
    assert!(wrong <= 15 * EACH, "{wrong} pages were asked of liars");
}

/// One ferry has the only copy of the last page and leaves soon. Its page is fetched while it's still there.
#[test]
fn the_rarest_page_is_fetched_before_its_only_owner_leaves() {
    let (mut most, mut leaves) = (ready(40, 100), ready(40, 100));
    most.has[39] = false;
    leaves.awake = (0, 250);
    assert_eq!(play(40, &mut [most.clone(), leaves.clone()], None).end, End::Whole);
    // In reading order, it would have been too late.
    assert_eq!(play(40, &mut [most, leaves], Some(0)).end, End::Stuck([39].into()));
}

#[test]
fn more_ferries_are_quicker_and_the_slow_ones_cost_nothing() {
    let time = |all: &mut [Ferry]| play(100, all, None).time;
    let one = time(&mut [ready(100, 100)]);
    let two = time(&mut [ready(100, 100), ready(100, 100)]);
    assert!(two * 10 <= one * 6, "one took {one} ms and two took {two} ms");
    let crawl = time(&mut [ready(100, 100), ready(100, 100), ready(100, 100), ready(100, 300)]);
    assert!(crawl <= two + 300, "a slow one made it {crawl} ms instead of {two}");
}

#[test]
fn the_rest_of_a_page_goes_to_somebody_much_quicker() {
    let mut crowd = Crowd::new(3, Have::none(3), 0);
    let (slow, quick) = (crowd.join(true), crowd.join(true));
    assert_eq!(crowd.next(0, None), Next::Wait, "nobody has answered yet");
    crowd.says(slow, Said::Has(Have::all(3)));
    assert_eq!(crowd.next(0, None), Next::Ask { page: 0, who: slow });
    assert!(!crowd.better(0, 0, slow, 9000), "nobody else has answered");
    crowd.says(quick, Said::Has(Have::all(3)));
    assert!(!crowd.better(0, 0, slow, 9000), "nobody knows how quick the other one is");
    let Next::Ask { page, who } = crowd.next(0, None) else { panic!("there's more to ask for") };
    assert_eq!(who, quick, "the one with nothing to do is asked first");
    assert!(!crowd.better(0, 0, slow, 9000), "it's busy");
    crowd.went(0, page, quick, Went::Sent(1000));
    assert!(crowd.better(0, 0, slow, 3001) && !crowd.better(0, 0, slow, 3000));
    assert!(!crowd.better(0, 0, quick, 9000), "it can't be better than itself");
    crowd.went(0, 0, slow, Went::Part(9000));
    assert_eq!(crowd.next(0, None), Next::Ask { page: 0, who: quick });
}

/// It has everything, it's quick and it says so. It's still not asked, even if that means the chapter never comes.
#[test]
fn whoever_never_listed_it_is_never_asked() {
    let silent = Ferry { listed: false, ..ready(9, 1) };
    let played = play(9, &mut [silent.clone(), ready(9, 300)], None);
    assert_eq!((played.end, played.asked), (End::Whole, vec![0, 9]));
    assert_eq!(play(9, &mut [silent], None).end, End::Stuck((0..9).collect()));
}

#[test]
fn being_stopped_is_nobodys_fault() {
    let mut crowd = Crowd::new(2, Have::none(2), 0);
    let who = crowd.join(true);
    crowd.says(who, Said::Has(Have::all(2)));
    for _ in 0..20 {
        assert_eq!(crowd.next(0, Some(0)), Next::Ask { page: 0, who });
        crowd.went(0, 0, who, Went::Spared);
    }
    assert_eq!(crowd.next(0, Some(0)), Next::Ask { page: 0, who });
    crowd.went(0, 0, who, Went::Sent(1));
    assert_eq!(crowd.next(0, Some(0)), Next::Ask { page: 1, who });
    // Something good that was already on its way doesn't make up for a lie.
    crowd.went(0, 1, who, Went::Changed);
    crowd.went(0, 1, who, Went::Sent(1));
    assert!(crowd.over(who) && crowd.over(99));
}

/// A few numbers for the paper, from this same pretend network. If the core changes them, this says so.
/// `MAKE=1 cargo test -p ferry-core --test crowd` writes them again.
#[test]
fn the_paper_gives_the_real_numbers() {
    let page = 100; // milliseconds for one page on one line
    let time = |all: &mut [Ferry]| {
        let played = play(200, all, None);
        assert_eq!(played.end, End::Whole);
        played.time
    };
    let liar = || Ferry { kind: Kind::Liar, ..ready(200, 1) };
    let crowd = |n| (0..n).map(|_| ready(200, page)).collect::<Vec<_>>();
    let alone: Vec<u64> = [1, 2, 4, 8].map(|n| time(&mut crowd(n))).into();
    let lied = time(&mut [crowd(2), vec![liar(), liar()]].concat());
    // Four ferries that each have about half of a chapter. One leaves for good at some moment.
    let (mut order, mut rare, mut could) = (0, 0, 0);
    let mut dice = 7u64;
    let mut roll = |n: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) % n
    };
    for _ in 0..8000 {
        let mut all: Vec<Ferry> =
            (0..4).map(|_| Ferry { has: (0..40).map(|_| roll(2) == 0).collect(), ..ready(40, page) }).collect();
        all[0].awake.1 = 100 + roll(600);
        if (0..40).all(|p| all.iter().any(|f| f.has[p])) {
            could += 1;
            order += u32::from(play(40, &mut all.clone(), Some(0)).end == End::Whole);
            rare += u32::from(play(40, &mut all, None).end == End::Whole);
        }
    }
    assert!(rare > order, "rarest first saved {rare} and reading order saved {order}");
    let said = format!(
        "{{\n  \"pages\": 200,\n  \"page_ms\": {page},\n  \"one_two_four_eight_ferries_ms\": {alone:?},\n  \"two_and_two_liars_ms\": {lied},\n  \"leaving\": {{ \"tried\": {could}, \"reading_order\": {order}, \"rarest_first\": {rare} }}\n}}\n"
    );
    let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper/results.json");
    if std::env::var("MAKE").is_ok() {
        std::fs::write(at, &said).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(at).unwrap(),
        said,
        "write them again, then read what the paper says about them"
    );
}
