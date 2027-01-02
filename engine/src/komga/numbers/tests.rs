use super::*;

/// Each is its own number if it has one, and its editions.
fn list(all: &[(Option<f64>, &str)]) -> Vec<One> {
    let one = |(own, prints): &(Option<f64>, &str)| One {
        own: own.map(|n| (n * 1000.0).round() as u32),
        prints: prints.split(' ').map(Into::into).collect(),
    };
    all.iter().map(one).collect()
}
fn numbers(known: &mut Numbers, all: &[(Option<f64>, &str)]) -> Vec<f64> {
    let all = list(all);
    give(known, &all);
    assert!(!give(known, &all), "a second look gives out nothing");
    told(known, &all).into_iter().map(|n| n.map_or(-2.0, |n| f64::from(n) / 1000.0)).collect()
}
fn finishes(known: &Numbers, all: &[(Option<f64>, &str)], number: f64) -> String {
    let all = list(all);
    let name = |(at, print): (usize, usize)| all.get(at).and_then(|one| one.prints.get(print)).cloned();
    meant(known, &all, number).into_iter().filter_map(name).collect::<Vec<_>>().join(" ")
}

#[test]
fn chapters_keep_their_own_numbers_if_they_can() {
    let new = |all: &[(Option<f64>, &str)]| numbers(&mut Numbers::new(), all);
    assert_eq!(new(&[(Some(1.0), "a"), (Some(2.5), "b"), (Some(9.0), "c")]), [1.0, 2.5, 9.0]);
    assert_eq!(new(&[(Some(1.0), "a"), (None, "b"), (None, "c"), (Some(2.0), "d")]), [1.0, 1.1, 1.2, 2.0]);
    assert_eq!(new(&[(Some(0.0), "a"), (Some(1.0), "b")]), [0.1, 1.0], "0 is how Mihon says nothing is read");
    let volumes = [(Some(1.0), "a"), (Some(2.0), "b"), (Some(1.0), "c"), (Some(2.0), "d")];
    assert_eq!(new(&volumes), [1.0, 2.0, 3.0, 4.0], "each volume starts again");
    assert_eq!(new(&[(None, "a"), (None, "b")]), [1.0, 2.0]);
    assert_eq!(new(&[(Some(3.0), "a b"), (Some(4.0), "c")]), [3.0, 4.0]);
    assert!(new(&[]).is_empty());
    let many: Vec<_> = (0..60).map(|n| (None, format!("x{n}"))).collect();
    let mut many: Vec<_> = many.iter().map(|(own, name)| (*own, name.as_str())).collect();
    many.push((Some(1.0), "z"));
    let all = new(&many);
    assert!(all.iter().zip(all.iter().skip(1)).all(|(a, b)| a < b), "there's no room before 1: {all:?}");
}
#[test]
fn a_new_chapter_never_changes_what_a_number_means() {
    let mut known = Numbers::new();
    let (was, now) = ([(Some(10.0), "a"), (Some(25.0), "b"), (Some(40.0), "c")], |own| {
        [(None, "x"), (Some(10.0), "a"), (own, "y"), (Some(25.0), "b"), (Some(40.0), "c"), (None, "z")]
    });
    assert_eq!(numbers(&mut known, &was), [10.0, 25.0, 40.0]);
    assert_eq!(finishes(&known, &now(Some(12.0)), 25.0), "a b", "before the new ones have numbers");
    assert_eq!(numbers(&mut known, &now(Some(12.0))), [1.0, 10.0, 12.0, 25.0, 40.0, 41.0]);
    assert_eq!(finishes(&known, &now(Some(12.0)), 25.0), "a b");
    assert_eq!(finishes(&known, &now(Some(12.0)), 12.0), "x a y");
    assert_eq!(finishes(&known, &now(Some(12.0)), 41.0), "x a y b c z");
    for no in [0.0, 11.0, 26.0, 99.0, -2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(finishes(&known, &now(None), no), "", "{no} isn't a chapter");
    }
}
#[test]
fn a_number_is_never_used_again() {
    let mut known = Numbers::new();
    numbers(&mut known, &[(Some(1.0), "a"), (Some(2.0), "b")]);
    let fixed = [(Some(1.0), "a"), (Some(2.0), "c")];
    assert_eq!(finishes(&known, &fixed, 2.0), "");
    assert_eq!(numbers(&mut known, &fixed), [1.0, 2.1]);
    assert_eq!(finishes(&known, &fixed, 2.0), "", "that one's gone");
    assert_eq!(finishes(&known, &fixed, 2.1), "a c");
    let other = [(Some(1.0), "a d"), (Some(2.0), "c"), (Some(3.0), "e")];
    assert_eq!(numbers(&mut known, &other), [1.0, 2.1, 3.0], "another edition is the same chapter");
    let apart = [(Some(1.0), "a"), (Some(2.0), "c"), (Some(3.0), "e"), (Some(4.0), "d")];
    assert_eq!(numbers(&mut known, &apart), [1.1, 2.1, 3.0, 4.0], "two chapters can't have one number");
    assert_eq!(finishes(&known, &apart, 1.0), "", "it could have meant either");
    assert_eq!(finishes(&known, &apart, 1.1), "a");
}
#[test]
fn an_edition_that_becomes_a_chapter_starts_again() {
    let (one, two, five) = ((Some(1.0), "a"), (Some(2.0), "b"), (Some(5.0), "c"));
    for (own, after) in [(3.0, true), (0.5, false)] {
        let mut known = Numbers::new();
        assert_eq!(numbers(&mut known, &[one, two, five]), [1.0, 2.0, 5.0]);
        assert_eq!(numbers(&mut known, &[(Some(1.0), "d a"), two, five]), [1.0, 2.0, 5.0]);
        assert_eq!(finishes(&known, &[(Some(1.0), "d a"), two, five], 5.0), "a b c", "the one that 5 knew of");
        let other = (Some(own), "d");
        let (apart, left) = if after {
            ([one, two, other, five], [two, other, five])
        } else {
            ([other, one, two, five], [other, two, five])
        };
        for known in [known.clone(), {
            let all = numbers(&mut known, &apart);
            assert_eq!(all, if after { [1.1, 2.0, 3.0, 5.0] } else { [0.5, 1.1, 2.0, 5.0] });
            assert_eq!(finishes(&known, &left, 5.0), "b c", "the other one is gone, and this has started again");
            assert_eq!(finishes(&known, &left, 1.0), "");
            assert_eq!(finishes(&known, &apart, own), if after { "a b d" } else { "d" });
            known
        }] {
            assert_eq!(finishes(&known, &apart, 5.0), "b c");
            assert_eq!(finishes(&known, &apart, 1.0), "", "you may have read either one");
        }
    }
}
#[test]
fn an_edition_that_joins_another_chapter_leaves_its_old_number_behind() {
    let mut known = Numbers::new();
    let (two, three) = ((Some(2.0), "b"), (Some(3.0), "c"));
    numbers(&mut known, &[(Some(1.0), "a"), two, three]);
    numbers(&mut known, &[(Some(1.0), "a d"), two, three]);
    let joined = [(Some(1.0), "a"), two, (Some(3.0), "d c")];
    assert_eq!(finishes(&known, &joined, 1.0), "");
    assert_eq!(finishes(&known, &joined, 3.0), "b c");
    assert_eq!(numbers(&mut known, &joined), [1.1, 2.0, 3.0]);
    assert_eq!(finishes(&known, &[two, (Some(3.0), "d")], 3.0), "b d");
    // One that takes the place of the first is what the number means now.
    let mut known = Numbers::new();
    numbers(&mut known, &[(Some(1.0), "a"), two]);
    assert_eq!(numbers(&mut known, &[(Some(1.0), "a e"), two]), [1.0, 2.0]);
    assert_eq!(numbers(&mut known, &[(Some(1.0), "e"), two]), [1.0, 2.0]);
    assert_eq!(finishes(&known, &[(Some(1.0), "e"), two], 2.0), "e b");
}
#[test]
fn a_number_that_could_mean_either_of_two_chapters_means_neither() {
    let (one, two) = ((Some(1.0), "a"), (Some(2.0), "b"));
    let mut known = Numbers::new();
    assert_eq!(numbers(&mut known, &[one, two, (Some(1.0), "c d"), (Some(2.0), "e")]), [1.0, 2.0, 3.0, 4.0]);
    let apart = [one, two, (Some(3.0), "d"), (Some(1.0), "c"), (Some(2.0), "e")];
    assert_eq!(finishes(&known, &apart, 3.0), "", "you read one of them, and nobody knows which");
    assert_eq!(numbers(&mut known, &apart), [1.0, 2.0, 3.1, 3.2, 4.0]);
    assert_eq!(finishes(&known, &apart, 3.0), "");
    assert_eq!(finishes(&known, &apart, 4.0), "a b e");
    assert_eq!(finishes(&known, &apart, 3.2), "a b d c");
    // One that was away when they parted doesn't bring the number back.
    let mut known = Numbers::new();
    numbers(&mut known, &[(Some(1.0), "a c d"), two]);
    assert_eq!(numbers(&mut known, &[one, two, (Some(3.0), "c")]), [1.1, 2.0, 3.0]);
    assert_eq!(finishes(&known, &[two, (Some(4.0), "d")], 1.0), "");
    assert_eq!(numbers(&mut known, &[two, (Some(4.0), "d")]), [2.0, 4.0]);
}
#[test]
fn two_chapters_that_were_one_for_a_while_start_again() {
    let (one, two, three) = ((Some(1.0), "a"), (Some(2.0), "b"), (Some(3.0), "c"));
    let mut known = Numbers::new();
    numbers(&mut known, &[one, two, three]);
    assert_eq!(numbers(&mut known, &[(Some(1.0), "a b"), three]), [1.0, 3.0]);
    assert_eq!(finishes(&known, &[one, two, three], 1.0), "", "Mihon was told 1 for both");
    assert_eq!(numbers(&mut known, &[one, two, three]), [1.1, 2.1, 3.0]);
    assert_eq!(numbers(&mut known, &[one, (Some(3.0), "b c")]), [1.1, 3.0], "it keeps the one it calls itself");
}
#[test]
fn the_same_pages_twice_have_one_number() {
    let mut known = Numbers::new();
    assert_eq!(numbers(&mut known, &[(Some(1.0), "a"), (Some(4.0), "a")]), [1.0, -2.0]);
    assert_eq!(numbers(&mut known, &[(Some(1.0), "a"), (Some(4.0), "a b")]), [1.0, 4.0]);
}
#[test]
fn a_chapter_that_moved_away_leaves_room_for_new_ones() {
    let mut known = Numbers::new();
    numbers(&mut known, &[(Some(4.0), "a"), (Some(5.0), "b"), (Some(6.0), "c")]);
    let was = known.clone();
    let now = [(Some(4.0), "a"), (Some(6.0), "c"), (Some(7.0), "d"), (Some(8.0), "e"), (Some(50.0), "b")];
    assert_eq!(numbers(&mut known, &now), [4.0, 6.0, 7.0, 8.0, 5.0]);
    assert_eq!(finishes(&known, &now, 8.0), "a c d e");
    assert_eq!(finishes(&known, &now, 5.0), "a b");
    let extra = [(Some(4.0), "a"), (Some(6.0), "c"), (None, "x"), (Some(7.0), "d"), (Some(50.0), "b")];
    assert_eq!(numbers(&mut was.clone(), &extra), [4.0, 6.0, 6.1, 7.0, 5.0], "7 is still for chapter 7");
    // There's no end to what can come right after 1.
    let (mut known, mut all) = (Numbers::new(), vec![(Some(1.0), "a"), (Some(2.0), "b")]);
    for new in ["c", "d", "e", "f"] {
        numbers(&mut known, &all);
        all.insert(1, (None, new));
    }
    assert_eq!(numbers(&mut known, &all), [1.0, 1.2, 1.001, 1.01, 1.1, 2.0]);
}
#[test]
fn how_far_you_are_goes_by_number_and_leaves_out_what_has_none() {
    let all = [(Some(1000), true), (None, false), (Some(3000), false), (Some(2000), true)];
    assert_eq!(far(all.into_iter()), (Some(2000), Some(3000)));
    assert_eq!(far([(None, true)].into_iter()), (None, None));
}
/// Chapters come, go, move, join and split, and get more editions. Whatever Mihon says later, an edition is only finished
/// by a number that could have meant it. This works that out from what Mihon was shown, not from what's written down.
#[test]
fn an_old_number_never_finishes_an_edition_it_didnt_mean() {
    let mut seed = 7_u64;
    let mut any = |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % most.max(1)
    };
    let (mut finished, mut parted) = (0, 0);
    for _ in 0..100 {
        let (mut known, mut all, mut count) = (Numbers::new(), Vec::<One>::new(), 0);
        // When each number was first shown, and every number each edition was ever shown with.
        let mut given = BTreeMap::<u32, usize>::new();
        let mut shown = BTreeMap::<String, BTreeSet<u32>>::new();
        for step in 0..30 {
            for _ in 0..any(3) {
                count += 1;
                let own = [None, Some(any(12) as u32 * 1000), Some(any(40) as u32 * 100)][any(3)];
                all.insert(any(all.len() + 1), One { own, prints: vec![format!("p{count}")] });
            }
            if !all.is_empty() {
                let (from, to) = (any(all.len()), any(all.len()));
                let print = any(all[from].prints.len());
                match any(7) {
                    0 => drop(all.remove(from)),
                    1 => all.swap(from, to),
                    2 if from != to => {
                        let more = std::mem::take(&mut all[from].prints);
                        all[to].prints.extend(more);
                        all.remove(from);
                    }
                    3 if all[from].prints.len() > 1 => {
                        let prints = vec![all[from].prints.remove(print)];
                        all.insert(to, One { own: [None, Some(any(12) as u32 * 1000)][any(2)], prints });
                    }
                    4 if all[from].prints.len() > 1 => drop(all[from].prints.remove(print)),
                    5 | 6 => {
                        count += 1;
                        all[from].prints.insert(print, format!("p{count}"));
                    }
                    _ => {}
                }
            }
            if any(3) > 0 {
                let before = known.clone();
                give(&mut known, &all);
                assert!(!give(&mut known, &all), "a second look gives out nothing");
                let told = told(&known, &all);
                let now: BTreeSet<u32> = told.iter().flatten().map(|n| there(*n).to_bits()).collect();
                assert_eq!(now.len(), all.len(), "each chapter has a number, and no two have the same");
                for (one, number) in all.iter().zip(&told) {
                    for print in &one.prints {
                        shown.entry(print.clone()).or_default().extend(number);
                    }
                    number.map(|number| given.entry(number).or_insert(step));
                }
                // A number is only lost if two chapters had it, or if its chapter had two.
                for (print, was) in before.iter().filter(|(print, was)| known.get(*print) != Some(was)) {
                    let has = |one: &&One| one.prints.iter().filter_map(|p| before.get(p)).any(|it| it.0 == was.0);
                    let two = |one: &One| one.prints.iter().filter_map(|p| before.get(p)).any(|it| it.0 != was.0);
                    let may = all.iter().filter(has).count() > 1 || all.iter().filter(has).any(two);
                    assert!(may, "{print} lost a number for nothing");
                    parted += 1;
                }
                for (at, number) in told.iter().enumerate() {
                    let Some(number) = number else { continue };
                    let meant = meant(&known, &all, f64::from(there(*number)));
                    assert!(meant.iter().any(|(it, _)| *it == at), "finishing a chapter finishes it");
                }
            }
            for (number, when) in &given {
                let meant = meant(&known, &all, f64::from(there(*number)));
                assert_eq!(meant.iter().map(|(at, _)| at).collect::<BTreeSet<_>>().len(), meant.len());
                for (at, print) in meant {
                    let print = &all[at].prints[print];
                    // It was shown with a number up to there, by then, and no other chapter here was ever shown with that.
                    let had = |print: &String, n: &u32| shown.get(print).is_some_and(|had| had.contains(n));
                    let other = |n: &u32| {
                        all.iter().enumerate().any(|(it, one)| it != at && one.prints.iter().any(|p| had(p, n)))
                    };
                    let all_had = shown.get(print).into_iter().flatten();
                    let was = |n: &u32| n <= number && given[n] <= *when && !other(n);
                    assert!(all_had.clone().any(was), "{number} finished {print}: {all_had:?}");
                    finished += 1;
                }
            }
        }
    }
    assert!(finished > 10_000 && parted > 50, "{finished} {parted}");
}
