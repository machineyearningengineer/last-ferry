//! One home sends pages to several people, in a pretend network. If its own line is the slow one, only a couple may go at
//! once, or nobody has a whole page to pass on until the end (spread.rs). If theirs are, more must go, or most of its line
//! stays empty. Nothing tells `Turns` which it is.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::needless_range_loop,
    clippy::unwrap_used
)]
use ferry_core::{
    Turns,
    turns::{FEW, Next},
};
use proptest::prelude::*;

/// Kilobytes a second in so many megabits a second.
fn mb(n: f64) -> f64 {
    n * 1e6 / 8.0 / 1024.0
}

/// One page somebody asked for.
struct Page {
    id: u64,
    to: usize,
    began: Option<f64>,
    /// When it was somebody else's turn halfway.
    stopped: f64,
    /// What we've handed over, and what has reached them. The computer keeps what's between.
    sent: f64,
    here: f64,
}
/// Kilobytes and kilobytes a second. Everybody wants `pages` pages, and asks for four at a time.
#[derive(Clone, Debug)]
struct Home {
    line: f64,
    theirs: Vec<f64>,
    pages: usize,
    page: f64,
    /// How much a computer takes before it says wait.
    keeps: f64,
}
/// How a line is shared by those who are using it: equally, except that nobody gets more than their own line takes.
fn shares(line: f64, theirs: &[f64], using: &[usize]) -> Vec<f64> {
    let mut each: Vec<f64> =
        using.iter().map(|to| theirs[*to] / using.iter().filter(|t| *t == to).count() as f64).collect();
    let mut order: Vec<usize> = (0..each.len()).collect();
    order.sort_by(|a, b| each[*a].total_cmp(&each[*b]));
    let mut left = line;
    for (n, i) in order.iter().enumerate() {
        each[*i] = each[*i].min(left / (each.len() - n) as f64);
        left -= each[*i];
    }
    each
}
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// What Ferry did first: two at a time, and another once one has taken five seconds.
    Two,
    Now,
}
struct Went {
    /// When each of them had everything, in seconds, soonest first.
    ends: Vec<f64>,
    /// The most that went at once.
    most: usize,
    /// The longest anybody waited for the rest of a page, in seconds.
    paused: f64,
}
impl Went {
    fn first(&self) -> f64 {
        self.ends[0]
    }
    fn last(&self) -> f64 {
        self.ends[self.ends.len() - 1]
    }
}
fn send(home: &Home, rule: Rule) -> Went {
    changing(home, rule, |_| home.line)
}
fn changing(home: &Home, rule: Rule, line: impl Fn(f64) -> f64) -> Went {
    const STEP: f64 = 5.0;
    let people = home.theirs.len();
    let (mut turns, mut all, mut now) = (Turns::default(), Vec::<Page>::new(), 0.0f64);
    let (mut asked, mut ends, mut most) = (vec![0; people], vec![0.0; people], 0);
    let mut paused = 0.0f64;
    while ends.contains(&0.0) {
        for to in 0..people {
            while asked[to] < home.pages && all.iter().filter(|p| p.to == to).count() < 4 {
                asked[to] += 1;
                let id = turns.ask(to, (home.page * 1024.0) as u64);
                all.push(Page { id, to, began: None, stopped: now, sent: 0.0, here: 0.0 });
            }
        }
        if rule == Rule::Now {
            while let Next::Go(id) = turns.next(now as u64) {
                let p = all.iter_mut().find(|p| p.id == id).unwrap();
                if p.sent > 0.0 && p.began.is_none() {
                    paused = paused.max((now - p.stopped) / 1000.0);
                }
                p.began = Some(now);
            }
        } else {
            let on = |p: &&Page| p.began.is_some() && p.sent < home.page;
            while all.iter().filter(on).filter(|p| now - p.began.unwrap() < 5000.0).count() < FEW {
                let sent = |to: usize| all.iter().filter(on).filter(|p| p.to == to).count();
                let next = all.iter().filter(|p| p.began.is_none()).min_by_key(|p| (sent(p.to), p.id)).map(|p| p.id);
                let Some(id) = next else { break };
                all.iter_mut().find(|p| p.id == id).unwrap().began = Some(now);
            }
        }
        most = most.max(all.iter().filter(|p| p.began.is_some() && p.sent < home.page).count());
        // Somebody whose turn was taken back still gets what's on its way.
        let moving: Vec<usize> =
            (0..all.len()).filter(|i| all[*i].sent > all[*i].here || all[*i].began.is_some()).collect();
        let shares = shares(line(now), &home.theirs, &moving.iter().map(|i| all[*i].to).collect::<Vec<_>>());
        now += STEP;
        for (i, share) in moving.iter().zip(shares) {
            let p = &mut all[*i];
            p.here = (p.here + share * STEP / 1000.0).min(if p.began.is_some() { home.page } else { p.sent });
            // It's handed over in pieces of 16 KB.
            let room = ((p.here + home.keeps) / 16.0).floor() * 16.0;
            let sent = if p.here + home.keeps >= home.page { home.page } else { room };
            if p.began.is_some() && sent > p.sent && p.sent < home.page {
                p.sent = sent;
                if rule == Rule::Now && !turns.sent(p.id, (sent * 1024.0) as u64, now as u64) {
                    (p.began, p.stopped) = (None, now);
                }
                if sent >= home.page {
                    turns.done(p.id);
                }
            }
        }
        all.retain(|p| p.here < home.page);
        for to in 0..people {
            if ends[to] == 0.0 && asked[to] == home.pages && !all.iter().any(|p| p.to == to) {
                ends[to] = now / 1000.0;
            }
        }
        assert!(now < 1e7, "it never ends: {home:?}");
    }
    ends.sort_by(f64::total_cmp);
    Went { ends, most, paused }
}
#[test]
fn a_sender_that_slows_down_stops_admitting_extra_pages() {
    let home = Home { line: mb(1000.0), theirs: vec![mb(16.0); 24], pages: 12, page: 500.0, keeps: 64.0 };
    for speed in [10.0, 20.0] {
        let line = |now| if now < 1800.0 { home.line } else { mb(speed) };
        let result = changing(&home, Rule::Now, line);
        assert!(result.most <= 32, "{} pages at once after falling to {speed} Mb/s", result.most);
        assert!(result.paused < 18.0, "paused for {}s", result.paused);
    }
}

#[test]
fn paused_pages_resume_even_when_the_original_two_are_still_busy() {
    let mut turns = Turns::default();
    let ids: Vec<_> = (0..8).map(|who| turns.ask(who, 3_000_000)).collect();
    for now in (0..=10_000).step_by(100) {
        for &id in &ids {
            if turns.goes(id) {
                turns.sent(id, now.min(900) * 2000 + now, now);
            }
        }
        while let Next::Go(_) = turns.next(now) {}
        if now == 1000 || now == 10_000 {
            assert!(ids.iter().all(|&id| turns.goes(id)), "missing a turn at {now}");
        }
        if now == 1800 {
            assert_eq!(ids.iter().filter(|&&id| turns.goes(id)).count(), FEW);
        }
    }
}

#[test]
fn a_quick_line_is_used() {
    for (their, people, pages, page) in [(16.0, 8, 4, 3000.0), (16.0, 24, 2, 3000.0), (16.0, 24, 12, 500.0)] {
        for keeps in [64.0, 200.0, 400.0] {
            let home = Home { line: mb(1000.0), theirs: vec![mb(their); people], pages, page, keeps };
            let (before, now) = (send(&home, Rule::Two), send(&home, Rule::Now));
            assert!(now.most >= people, "only {} at once: {home:?}", now.most);
            assert!(now.last() * 1.9 <= before.last(), "{} and it was {}: {home:?}", now.last(), before.last());
            assert!(now.first() <= before.first() + 0.1, "{} and it was {}: {home:?}", now.first(), before.first());
        }
    }
}
/// Finding out that there's no room takes a moment, and that's all it may cost: a second, and what the computers of the six
/// who were let in had taken already. Finding out again later costs a twentieth.
#[test]
fn a_slow_line_still_finishes_somebody_early() {
    for (line, people, pages, page) in
        [(40.0, 8, 2, 3000.0), (40.0, 24, 4, 3000.0), (40.0, 24, 12, 500.0), (10.0, 8, 4, 500.0), (10.0, 24, 12, 500.0)]
    {
        for keeps in [64.0, 200.0, 400.0] {
            let home = Home { line: mb(line), theirs: vec![mb(1000.0); people], pages, page, keeps };
            let (before, now) = (send(&home, Rule::Two), send(&home, Rule::Now));
            let cost = 1.0 + 6.0 * keeps / home.line + before.first() / 20.0;
            assert!(now.first() <= before.first() + cost, "{} and it was {}: {home:?}", now.first(), before.first());
            assert!(now.last() <= before.last() + 0.1, "{} and it was {}: {home:?}", now.last(), before.last());
        }
    }
}
/// Sixty homes nobody chose, from bad lines to very good ones, with friends whose lines are all different. Trying costs
/// the first one a little on the slowest lines. The last one is never noticeably later, and nobody is left halfway through
/// a page for so long that they give up, which is after 20 seconds.
#[test]
fn never_much_worse_than_two_at_a_time() {
    let mut seed = 7u64;
    let mut some = |least: f64, most: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        least * (most / least).powf((seed >> 33) as f64 / (1u64 << 31) as f64)
    };
    let (mut late, mut sooner) = (0, 0);
    for _ in 0..60 {
        let people = some(2.0, 32.0) as usize;
        let (line, theirs) = (mb(some(3.0, 500.0)), (0..people).map(|_| mb(some(1.0, 200.0))).collect());
        let (pages, page, keeps) = (some(1.0, 7.0) as usize, some(300.0, 4000.0), some(64.0, 500.0));
        let home = Home { line, theirs, pages, page, keeps };
        let (before, now) = (send(&home, Rule::Two), send(&home, Rule::Now));
        assert!(now.first() <= before.first() + 8.0, "{} and it was {}: {home:?}", now.first(), before.first());
        assert!(now.last() <= before.last() * 1.05 + 0.5, "{} and it was {}: {home:?}", now.last(), before.last());
        assert!(now.paused < 18.0, "stopped for {} seconds: {home:?}", now.paused);
        late += usize::from(now.first() > before.first() + 1.0);
        sooner += usize::from(now.last() < before.last() * 0.9);
    }
    assert!(late <= 6 && sooner >= 10, "the first is later in {late}, and the last is sooner in {sooner}");
}

/// Sixteen lines from one address stop reading. Everybody else goes within a second, and one after another after that.
#[test]
fn whoever_stops_reading_holds_nobody_up() {
    let mut turns = Turns::default();
    let bad: Vec<u64> = (0..16).map(|_| turns.ask(0, 3 << 20)).collect();
    let mut on = Vec::new();
    while let Next::Go(id) = turns.next(0) {
        assert!(turns.sent(id, 200 << 10, 0));
        on.push(id);
    }
    assert_eq!(on, bad[..FEW]);
    let mut now = 500;
    for honest in 1..20 {
        let (id, asked) = (turns.ask(honest, 3 << 20), now);
        while !turns.goes(id) {
            match turns.next(now) {
                Next::Later(at) => now = at,
                next => assert!(next != Next::Nobody),
            }
        }
        assert!(now - asked <= 1100, "they waited {} ms", now - asked);
        now += 700;
        assert!(turns.sent(id, 3 << 20, now));
        turns.done(id);
    }
}
/// They read just enough to look alive. Then it's five seconds, and no more.
#[test]
fn whoever_reads_as_little_as_they_can_holds_nobody_up_for_long() {
    let mut turns = Turns::default();
    let bad: Vec<u64> = (0..16).map(|_| turns.ask(0, 3 << 20)).collect();
    let (mut now, mut had) = (0, 0);
    let honest = turns.ask(1, 3 << 20);
    while !turns.goes(honest) {
        while let Next::Go(id) = turns.next(now) {
            assert!(id != honest || now <= 5100, "they waited {now} ms");
        }
        (now, had) = (now + 100, had + 1000);
        for id in bad.iter().filter(|id| turns.goes(**id)).collect::<Vec<_>>() {
            assert!(turns.sent(*id, had, now));
        }
    }
}
/// One address can't show that there's room for more, however many pages it asks for and however quickly it takes them.
#[test]
fn one_address_never_gets_more_than_two() {
    let home = Home { line: mb(1000.0), theirs: vec![mb(16.0)], pages: 40, page: 500.0, keeps: 100.0 };
    assert_eq!(send(&home, Rule::Now).most, FEW);
}

proptest! {
    /// Whatever happens in whatever order: the next look is always later than now, so nobody asks again and again. Whoever
    /// is being sent the least goes first. When nobody's going, somebody can. And in the end everybody has had a turn.
    #[test]
    fn everybody_gets_a_turn(steps in prop::collection::vec((0u8..4, 0u8..6, 1u64..400), 1..200)) {
        let (mut turns, mut now) = (Turns::default(), 0u64);
        // Their number, who they are, how much they have, whether they're going, and whether they ever were.
        let mut all: Vec<(u64, u8, u64, bool, bool)> = Vec::new();
        let ends = (0..4000).map(|n| (if n % 2 == 0 { 2 } else { 3 }, n as u8, 100));
        for (what, who, n) in steps.into_iter().chain(ends) {
            now += n;
            match what {
                0 => all.push((turns.ask(who, 100_000), who, 0, false, false)),
                1 | 2 => for x in all.iter_mut().filter(|x| x.3 && (what == 2 || x.1 == who)) {
                    x.2 += n * 100;
                    x.3 = turns.sent(x.0, x.2, now);
                },
                _ => {
                    let done = all.iter().position(|x| x.3 && x.2 >= 100_000);
                    done.into_iter().for_each(|at| turns.done(all.remove(at).0));
                }
            }
            loop {
                let next = turns.next(now);
                // It may have taken turns back first.
                all.iter_mut().for_each(|x| x.3 = turns.goes(x.0) && next != Next::Go(x.0));
                let going = |who: u8| all.iter().filter(|x| x.3 && x.1 == who).count();
                match next {
                    Next::Go(id) => {
                        let at = all.iter().position(|x| x.0 == id).unwrap();
                        let least = all.iter().filter(|x| !x.3).map(|x| going(x.1)).min();
                        prop_assert!(all[at].4 || Some(going(all[at].1)) == least);
                        (all[at].3, all[at].4) = (true, true);
                    }
                    Next::Later(at) => {
                        prop_assert!(at > now && all.iter().any(|x| x.3));
                        break;
                    }
                    Next::Nobody => {
                        prop_assert!(all.iter().all(|x| turns.goes(x.0)));
                        break;
                    }
                }
            }
        }
        prop_assert!(all.is_empty(), "{} are left", all.len());
    }
}
