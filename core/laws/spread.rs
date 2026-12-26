//! One home has a new chapter and everybody wants it at the same moment. Each of them runs the real core, and passes on
//! what it has. No way of sharing can take less than `pages + floor(log2(people))` rounds, where a round is one page from
//! one home (Mundinger, Weber and Weiss, 2006, theorem 3). Here's how close we get.
#![allow(clippy::arithmetic_side_effects, clippy::as_conversions, clippy::indexing_slicing, clippy::unwrap_used)]
use ferry_core::{
    Crowd, Have, Turns,
    crowd::{HANDS, Next, Said, Went},
    turns,
};

/// The same as in the engine: how often everybody is asked what they have, and how often somebody waiting thinks again.
const LOOK: f64 = 2000.0;
const MOMENT: f64 = 1000.0;
/// Milliseconds for one page when it has a home's whole line to itself. That's 500 KB at 10 megabits a second.
const PAGE: f64 = 400.0;
const BYTES: f64 = 500_000.0;

/// One page on its way, or waiting for its turn.
struct Going {
    to: usize,
    from: usize,
    page: usize,
    left: f64,
    first: f64,
    began: f64,
    thought: f64,
    /// Their number at the home it comes from, and whether it's their turn.
    id: u64,
    turn: bool,
}
impl Going {
    fn pace(&self, now: f64) -> u64 {
        ((now - self.began) / (self.first - self.left).max(0.001) * 2.0) as u64 + 1
    }
}
/// How long it takes until everybody has everything, compared with the best there is.
fn spread(pages: usize, people: usize) -> f64 {
    let all = people + 1;
    let mut have: Vec<Have> = (0..all).map(|n| if n == 0 { Have::all(pages) } else { Have::none(pages) }).collect();
    let mut crowds: Vec<Crowd> = (0..all as u64)
        .map(|n| {
            let mut crowd = Crowd::new(pages, Have::none(pages), n.wrapping_mul(0x1234_5678_9abc_def1));
            (0..all).for_each(|_| _ = crowd.join(true));
            crowd
        })
        .collect();
    // Nobody starts at quite the same moment.
    let mut looks: Vec<f64> = (0..all).map(|n| (n * 37 % 100) as f64).collect();
    let (mut now, mut going, mut parts) = (0.0f64, Vec::<Going>::new(), vec![vec![1.0f64; pages]; all]);
    let mut turns: Vec<Turns<usize>> = (0..all).map(|_| Turns::default()).collect();
    let mut done = vec![false; all];
    done[0] = true;
    loop {
        for me in 1..all {
            if !done[me] && looks[me] <= now {
                looks[me] = now + LOOK;
                for (who, has) in have.iter().enumerate() {
                    let said = if who == me { Have::none(pages) } else { has.clone() };
                    crowds[me].says(who, Said::Has(said));
                }
            }
            while !done[me] && going.iter().filter(|g| g.to == me).count() < HANDS {
                match crowds[me].next(now as u64, None) {
                    Next::Ask { page, who } => {
                        let left = parts[me][page];
                        let (began, thought) = (now, now);
                        let id = turns[who].ask(me, (left * BYTES) as u64);
                        going.push(Going {
                            to: me,
                            from: who,
                            page,
                            left,
                            first: left,
                            began,
                            thought,
                            id,
                            turn: false,
                        });
                    }
                    Next::Done if !going.iter().any(|g| g.to == me) => done[me] = true,
                    _ => break,
                }
            }
        }
        if done.iter().all(|d| *d) {
            return now / ((pages + people.ilog2() as usize) as f64 * PAGE);
        }
        for (from, turns) in turns.iter_mut().enumerate() {
            while let turns::Next::Go(id) = turns.next(now as u64) {
                going.iter_mut().find(|g| g.from == from && g.id == id).unwrap().turn = true;
            }
        }
        // A home's line is shared between the pages that are going out.
        let mut busy = vec![0usize; all];
        going.iter().filter(|g| g.turn).for_each(|g| busy[g.from] += 1);
        let speed = |g: &Going| if g.turn { 1.0 / (PAGE * busy[g.from] as f64) } else { 0.0 };
        let ends = going.iter().filter(|g| g.turn).map(|g| g.left / speed(g));
        let asks = looks.iter().skip(1).map(|at| at - now).filter(|t| *t > 0.0);
        let step = ends.chain(asks).fold(100.0, f64::min).max(0.001);
        now += step;
        for g in &mut going {
            g.left -= step * speed(g);
            g.turn = g.turn && turns[g.from].sent(g.id, ((g.first - g.left) * BYTES) as u64, now as u64);
        }
        let better = |g: &mut Going| {
            let think = g.left > 1e-6 && now - g.thought > MOMENT;
            if think {
                g.thought = now;
            }
            think && crowds[g.to].better(now as u64, g.page, g.from, g.pace(now))
        };
        let changed: Vec<Going> = going.extract_if(.., better).collect();
        for g in changed {
            turns[g.from].done(g.id);
            parts[g.to][g.page] = g.left;
            crowds[g.to].went(now as u64, g.page, g.from, Went::Part(g.pace(now)));
        }
        for g in going.extract_if(.., |g| g.left <= 1e-6).collect::<Vec<_>>() {
            turns[g.from].done(g.id);
            have[g.to].add(g.page);
            crowds[g.to].went(now as u64, g.page, g.from, Went::Sent(g.pace(now)));
        }
    }
}

/// `MAKE=1 cargo test -p ferry-core --test spread` writes the numbers in the paper again.
#[test]
fn close_to_the_best_there_is() {
    let people = [1, 3, 7, 15, 31];
    let times: Vec<f64> = people.iter().map(|n| (spread(40, *n) * 10.0).round() / 10.0).collect();
    assert!(times.iter().all(|t| *t <= 2.2), "{times:?} times the best there is");
    let said = format!(
        "{{\n  \"pages\": 40,\n  \"people\": {people:?},\n  \"times_the_best\": {times:?},\n  \"one_source_alone\": {:.1}\n}}\n",
        31.0 * 40.0 / 44.0
    );
    let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper/spread.json");
    if std::env::var("MAKE").is_ok() {
        std::fs::write(at, &said).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(at).unwrap(),
        said,
        "write them again, then read what the paper says about them"
    );
}
