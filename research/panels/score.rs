//! Scores the panel finder on pages drawn from numbers. See `research/panels/README.md`.
#![allow(clippy::unwrap_used, clippy::panic)] // it stops at the first thing wrong
#[path = "../../core/laws/panels/ink.rs"]
mod ink;
#[path = "../../core/laws/panels/marks.rs"]
mod marks;
#[path = "../../core/laws/panels/pages.rs"]
mod pages;
use ferry_panels::{Found, Panel, SURE, find, in_order};
use marks::Marks;
use pages::{Kind, Page, draw};
use std::{collections::HashMap, fmt::Write as _, fs, path::Path, time::Instant};

/// Pages it was tuned on, and pages kept aside until the end.
const TUNED: std::ops::Range<u64> = 0..40;
const ASIDE: std::ops::Range<u64> = 1_000..1_060;

impl Marks {
    fn join(&mut self, o: &Self) {
        self.pages += o.pages;
        self.real += o.real;
        self.found += o.found;
        self.right += o.right;
        self.close += o.close;
        self.exact += o.exact;
        self.ordered += o.ordered;
        self.in_order += o.in_order;
        self.wrong += o.wrong;
    }
}

fn real(page: &Page) -> Vec<Panel> {
    let (w, h) = (page.wide as f32, page.tall as f32);
    page.truth.iter().map(|b| Panel { left: b[0] / w, top: b[1] / h, right: b[2] / w, bottom: b[3] / h }).collect()
}
fn share(part: usize, all: usize) -> String {
    if all == 0 { "–".into() } else { format!("{:.1}", 100.0 * part as f64 / all as f64) }
}
fn row(name: &str, m: &Marks) -> String {
    format!(
        "{name:<12}{:>6}{:>10}{:>8}{:>8}{:>8}{:>8}{:>8}",
        m.pages,
        share(m.right, m.found),
        share(m.right, m.real),
        share(m.close, m.real),
        share(m.exact, m.pages),
        share(m.in_order, m.ordered),
        m.wrong
    )
}
/// A table with a row for each kind of page. `look` says what was found on one.
fn table(title: &str, seeds: &std::ops::Range<u64>, look: impl Fn(Kind, u64, &Page) -> Vec<Panel> + Sync) -> String {
    let mut out = format!(
        "\n{title}\n{:<12}{:>6}{:>10}{:>8}{:>8}{:>8}{:>8}{:>8}\n",
        "", "pages", "precision", "recall", "close", "exact", "order", "wrong"
    );
    let rows: Vec<Marks> = std::thread::scope(|s| {
        let look = &look;
        let all: Vec<_> = Kind::ALL
            .iter()
            .map(|&kind| {
                let seeds = seeds.clone();
                s.spawn(move || {
                    let mut marks = Marks::default();
                    for seed in seeds {
                        let page = draw(kind, seed);
                        marks.add(&look(kind, seed, &page), &real(&page));
                    }
                    marks
                })
            })
            .collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut all = Marks::default();
    for (kind, marks) in Kind::ALL.iter().zip(&rows) {
        all.join(marks);
        writeln!(out, "{}", row(&format!("{kind:?}"), marks)).unwrap();
    }
    writeln!(out, "{}", row("All", &all)).unwrap();
    out
}
fn look(page: &Page) -> Found {
    find(&page.gray, page.wide, page.tall, page.right_to_left)
}

/// What another finder said about the same pages, put in order by the same rule.
fn theirs(file: &Path) -> HashMap<String, Vec<Panel>> {
    let mut out: HashMap<String, Vec<Panel>> = HashMap::new();
    for line in fs::read_to_string(file).unwrap().lines() {
        let mut words = line.split_whitespace();
        let all = out.entry(words.next().unwrap().into()).or_default();
        let n: Vec<f32> = words.map(|w| w.parse().unwrap()).collect();
        if let [left, top, right, bottom] = n[..] {
            all.push(Panel { left, top, right, bottom });
        }
    }
    out
}

/// Writes pages as plain pictures, with what was found beside them.
fn save(folder: &Path, seeds: &std::ops::Range<u64>) {
    fs::create_dir_all(folder).unwrap();
    for kind in Kind::ALL {
        for seed in seeds.clone() {
            let page = draw(kind, seed);
            let name = folder.join(format!("{kind:?}-{seed}"));
            let mut file = format!("P5\n{} {}\n255\n", page.wide, page.tall).into_bytes();
            file.extend(&page.gray);
            fs::write(name.with_extension("pgm"), file).unwrap();
            fs::write(name.with_extension("txt"), say(&look(&page))).unwrap();
        }
    }
}
fn say(found: &Found) -> String {
    let mut out = format!("{:.3}\n", found.confidence);
    for p in &found.panels {
        writeln!(out, "{:.4} {:.4} {:.4} {:.4}", p.left, p.top, p.right, p.bottom).unwrap();
    }
    out
}

fn time() -> String {
    let mut out =
        String::from("\nTime to find one page’s panels, in milliseconds. One core, and the picture is already open.\n");
    for (name, kind, wide, tall) in [
        ("Page", Kind::Grid, 1_600, 2_400),
        ("Spread", Kind::Spread, 3_200, 2_300),
        ("Strip", Kind::Strip, 800, 12_000),
    ] {
        let mut all: Vec<f64> = (0..40)
            .map(|seed| {
                let small = draw(kind, seed);
                let gray: Vec<u8> = (0..wide * tall)
                    .map(|n| small.gray[n / wide * small.tall / tall * small.wide + n % wide * small.wide / wide])
                    .collect();
                let from = Instant::now();
                std::hint::black_box(find(&gray, wide, tall, false));
                from.elapsed().as_secs_f64() * 1_000.0
            })
            .collect();
        all.sort_by(f64::total_cmp);
        writeln!(out, "{name:<8}{wide:>6} × {tall:<7}middle {:>6.1}   slowest {:>6.1}", all[20], all[39]).unwrap();
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["save", folder] => save(Path::new(folder), &ASIDE),
        ["save-tuned", folder] => save(Path::new(folder), &TUNED),
        // One plain picture, from somewhere else.
        ["page", file, way] => {
            let bytes = fs::read(file).unwrap();
            let head: Vec<&[u8]> = bytes.splitn(4, |b| b.is_ascii_whitespace()).collect();
            let size = |n: usize| std::str::from_utf8(head[n]).unwrap().parse().unwrap();
            print!("{}", say(&find(&head[3][4..], size(1), size(2), way == "rtl")));
        }
        ["tune"] => {
            print!("{}", table("Everything it found", &TUNED, |_, _, page| look(page).panels));
            print!("{}", table("Only when it’s sure", &TUNED, |_, _, page| look(page).sure().to_vec()));
            print!("{}", time());
        }
        // What each way of saying “sure enough” would cost.
        ["sure"] => {
            println!("at least   stepped   right   wrong");
            let all: Vec<(f32, bool)> = Kind::ALL
                .iter()
                .flat_map(|&kind| TUNED.map(move |seed| draw(kind, seed)))
                .filter_map(|page| {
                    let (found, mut marks) = (look(&page), Marks::default());
                    marks.add(&found.panels, &real(&page));
                    (!found.panels.is_empty()).then_some((found.confidence, marks.wrong == 0))
                })
                .collect();
            for at in 0..20 {
                let least = at as f32 / 20.0;
                let count = |right: bool| all.iter().filter(|(c, r)| *c >= least && *r == right).count();
                println!("{least:>8.2}{:>10}{:>8}{:>8}", count(true) + count(false), count(true), count(false));
            }
        }
        // Names the tuned pages a reader would be led through wrongly.
        ["wrong"] => {
            for kind in Kind::ALL {
                for seed in TUNED {
                    let page = draw(kind, seed);
                    let mut marks = Marks::default();
                    marks.add(look(&page).sure(), &real(&page));
                    if marks.wrong > 0 {
                        println!("{kind:?}-{seed}");
                    }
                }
            }
        }
        ["compare", file] => {
            let found = theirs(Path::new(file));
            let name = |kind: Kind, seed: u64| format!("{kind:?}-{seed}");
            print!(
                "{}",
                table("Apple’s Vision, on the same pages", &ASIDE, |kind, seed, page| {
                    found
                        .get(&name(kind, seed))
                        .map_or(vec![], |all| in_order(all, page.wide as f32 / page.tall as f32, page.right_to_left))
                })
            );
        }
        ["time"] => print!("{}", time()),
        _ => {
            print!(
                "{}",
                table(
                    &format!("Shown to the reader: only pages it’s at least {SURE} sure of"),
                    &ASIDE,
                    |_, _, page| look(page).sure().to_vec()
                )
            );
            print!("{}", table("Everything it found, sure or not", &ASIDE, |_, _, page| look(page).panels));
        }
    }
}
