//! One chapter can be in several series, so a choice for one can count for all of them.
use super::*;

/// The series each chapter is in, as folders. The first chapter of a folder is where its choice is written.
struct Shelves {
    reader: Reader,
    all: Vec<Made>,
}
impl Shelves {
    fn new(folders: &[(&str, &[usize])]) -> Shelves {
        let all = (0..5u8).map(|n| made(n + 5, &[u32::from(n) * 10 + 1, u32::from(n) * 10 + 2], 1, None)).collect();
        let shelves = Shelves { reader: Reader::new(), all };
        folders.iter().for_each(|(name, chapters)| chapters.iter().for_each(|n| shelves.puts(name, *n)));
        shelves
    }
    fn puts(&self, folder: &str, chapter: usize) {
        self.reader.save(&format!("/comics/{folder}/Chapter {chapter}.cbz"), &self.all[chapter], None);
    }
    fn takes(&self, folder: &str, chapter: usize) {
        self.live().forget(Path::new(&format!("/comics/{folder}/Chapter {chapter}.cbz"))).unwrap();
        self.live().settle().unwrap();
    }
    fn live(&self) -> &Shelf {
        &self.reader.shelf
    }
}
fn series(shelf: &Shelf, folder: &str) -> crate::shelf::Series {
    shelf.series_at(format!("{folder}/").as_bytes()).unwrap().unwrap()
}
fn turns(shelf: &Shelf, folder: &str, way: &str) {
    shelf.turn(&series(shelf, folder), Way::read(way)).unwrap();
}
fn reads(shelf: &Shelf, folder: &str) -> &'static str {
    shelf.way(&series(shelf, folder)).unwrap().map_or("auto", Way::name)
}
fn wants(live: &Shelf, script: &[(&str, &str)]) -> Vec<Put> {
    let home = a_home();
    let copy = live.copy_to(&home.home).unwrap();
    let before = copy.facts().unwrap();
    script.iter().for_each(|(folder, way)| turns(&copy, folder, way));
    live.set("script", "it").unwrap();
    copy.puts(before, live).unwrap()
}
fn yes(live: &Shelf, puts: &[Put]) -> R<()> {
    live.approve("it", puts, || Ok(()))
}

#[test]
fn a_script_cannot_put_personal_metadata_on_its_undo_list() {
    let it = Shelves::new(&[("Alpha", &[1])]);
    let live = it.live();
    let mut row = wants(live, &[("Alpha", "rtl")])[0].json();
    for what in ["rating", "tag", "nickname", "renumber", "order", "jacket", "private"] {
        row["what"] = what.into();
        assert!(Put::read(&row).is_none());
    }
    let home = a_home();
    let copy = live.copy_to(&home.home).unwrap();
    let before = copy.facts().unwrap();
    copy.rename(&series(&copy, "Alpha"), "New").unwrap();
    assert!(copy.puts(before, live).is_err());
    assert_eq!(series(live, "Alpha").display(), "Alpha");
}
#[test]
fn undo_restores_a_choice_even_if_its_first_chapter_is_gone() {
    let it = Shelves::new(&[("Alpha", &[0, 1])]);
    let live = it.live();
    turns(live, "Alpha", "ltr");
    it.takes("Alpha", 0);
    assert_eq!(reads(live, "Alpha"), "ltr");
    yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
    assert_eq!(reads(live, "Alpha"), "rtl");
    live.put_back_all().unwrap();
    assert_eq!(reads(live, "Alpha"), "ltr");
}
#[test]
fn every_series_it_counts_for_is_on_the_list_and_gets_its_own_back() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[1, 2])]);
    let live = it.live();
    turns(live, "Zed", "ltr");
    turns(live, "Alpha", "auto");
    it.puts("Zed", 0);
    turns(live, "Zed", "ltr");
    let puts = wants(live, &[("Alpha", "rtl")]);
    assert_eq!(live.listed(&puts).unwrap(), ["“Alpha”: reads auto → rtl", "“Zed”: reads ltr → rtl"]);
    yes(live, &puts).unwrap();
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("rtl", "rtl"));
    live.put_back_all().unwrap();
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("auto", "ltr"));
}
#[test]
fn only_the_last_choice_for_a_series_is_on_the_list() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[0, 1])]);
    let live = it.live();
    turns(live, "Zed", "ltr");
    // The second one says what Zed had, and it still has to be done.
    let puts = wants(live, &[("Alpha", "rtl"), ("Zed", "ltr")]);
    assert_eq!(live.listed(&puts).unwrap(), ["“Alpha”: reads auto → rtl"]);
    yes(live, &puts).unwrap();
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("rtl", "ltr"));
}
#[test]
fn a_choice_since_the_trial_stops_it() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[0, 1])]);
    let live = it.live();
    let puts = wants(live, &[("Alpha", "rtl")]);
    turns(live, "Zed", "down");
    assert!(yes(live, &puts).is_err());
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("auto", "down"));
    // So does another series that has it now.
    let puts = wants(live, &[("Alpha", "rtl")]);
    it.puts("New", 1);
    assert!(yes(live, &puts).is_err());
    assert_eq!((reads(live, "Alpha"), reads(live, "New")), ("auto", "auto"));
}
#[test]
fn undo_leaves_a_choice_made_since_on_another_chapter() {
    let it = Shelves::new(&[("Tide", &[1])]);
    let live = it.live();
    turns(live, "Tide", "ltr");
    ahead(live);
    yes(live, &wants(live, &[("Tide", "rtl")])).unwrap();
    it.puts("Tide", 0);
    turns(live, "Tide", "down");
    live.put_back_all().unwrap();
    assert_eq!(reads(live, "Tide"), "down");
}
/// Beta has a choice of its own when a script turns Alpha, and then Alpha's chapter goes there too.
fn shared_since(moved: bool, fast: bool) -> (Shelves, (usize, usize)) {
    let it = Shelves::new(&[("Alpha", &[1]), ("Beta", &[0])]);
    let live = it.live();
    turns(live, "Beta", "ltr");
    if fast {
        ahead(live);
    }
    yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
    it.puts("Beta", 1);
    if moved {
        it.takes("Alpha", 1);
    }
    let undone = live.put_back_all().unwrap();
    (it, undone)
}
#[test]
fn undo_leaves_a_choice_whose_chapter_is_in_another_series_since() {
    for (moved, fast) in [(false, false), (false, true), (true, false), (true, true)] {
        let (it, undone) = shared_since(moved, fast);
        // It reads like any other shelf where these files came together, and undo doesn't make it forget what you chose.
        assert_eq!((undone, reads(it.live(), "Beta")), ((0, 1), "rtl"));
    }
}
#[test]
fn undo_leaves_a_later_choice_that_is_off_the_shelf() {
    for fast in [false, true] {
        let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[0, 1])]);
        let live = it.live();
        turns(live, "Zed", "ltr");
        if fast {
            ahead(live);
        }
        yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
        turns(live, "Zed", "down");
        it.takes("Zed", 0);
        it.takes("Zed", 1);
        assert_eq!(live.put_back_all().unwrap().0, 0);
        it.puts("Zed", 0);
        it.puts("Zed", 1);
        assert_eq!(reads(live, "Zed"), "down");
    }
}
#[test]
fn undo_never_beats_a_later_choice_that_comes_back() {
    for fast in [false, true] {
        let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[1, 2])]);
        let live = it.live();
        turns(live, "Zed", "ltr");
        if fast {
            ahead(live);
        }
        yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
        it.puts("Zed", 0);
        turns(live, "Zed", "down");
        it.takes("Zed", 0);
        live.put_back_all().unwrap();
        it.puts("Zed", 0);
        assert_eq!(reads(live, "Zed"), "down");
    }
}
#[test]
fn undo_leaves_a_later_choice_when_the_whole_series_is_gone() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[2])]);
    let live = it.live();
    yes(live, &wants(live, &[("Alpha", "rtl"), ("Zed", "ltr")])).unwrap();
    // Nobody chooses within a few milliseconds of saying yes. If they did, undo would leave both alone.
    std::thread::sleep(std::time::Duration::from_millis(50));
    turns(live, "Zed", "down");
    it.takes("Zed", 2);
    // What's still here is put back all the same.
    assert_eq!(live.put_back_all().unwrap(), (1, 1));
    it.puts("Zed", 2);
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("auto", "down"));
}
#[test]
fn undo_says_so_when_it_leaves_choices_that_cancel_out() {
    let it = Shelves::new(&[("Alpha", &[1, 3]), ("Mid", &[3]), ("Zed", &[2])]);
    let live = it.live();
    turns(live, "Zed", "ltr");
    let puts = wants(live, &[("Alpha", "ltr"), ("Mid", "auto")]);
    assert!(live.listed(&puts).unwrap().is_empty());
    yes(live, &puts).unwrap();
    it.puts("Alpha", 2);
    assert_eq!(live.put_back_all().unwrap(), (0, 1));
}
#[test]
fn undo_leaves_choices_when_a_chapter_switches_between_shared_folders() {
    let it = Shelves::new(&[("Alpha", &[2]), ("Mid", &[3]), ("Zed", &[3])]);
    let live = it.live();
    it.puts("Mid", 1);
    turns(live, "Mid", "ltr");
    yes(live, &wants(live, &[("Zed", "auto")])).unwrap();
    it.puts("Zed", 1);
    it.takes("Mid", 1);
    assert_eq!((reads(live, "Mid"), reads(live, "Zed")), ("auto", "auto"));
    assert_eq!(live.put_back_all().unwrap(), (0, 1));
    assert_eq!((reads(live, "Mid"), reads(live, "Zed")), ("auto", "auto"));
}
#[test]
fn undo_reads_a_list_saved_before_it_kept_folder_names() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[0, 1])]);
    let live = it.live();
    turns(live, "Zed", "ltr");
    yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
    let mut saved: Value = serde_json::from_str(&live.own("undo").unwrap().unwrap()).unwrap();
    saved[0].as_object_mut().unwrap().remove("folders").unwrap();
    live.set("undo", &saved.to_string()).unwrap();
    assert_eq!(live.put_back_all().unwrap(), (2, 0));
    assert_eq!((reads(live, "Alpha"), reads(live, "Zed")), ("auto", "ltr"));
}
#[test]
fn undo_still_works_after_a_folder_has_another_name() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Zed", &[0, 1])]);
    let live = it.live();
    turns(live, "Zed", "ltr");
    yes(live, &wants(live, &[("Alpha", "rtl")])).unwrap();
    [0, 1].iter().for_each(|n| it.puts("Yak", *n));
    [0, 1].iter().for_each(|n| it.takes("Zed", *n));
    assert_eq!(reads(live, "Yak"), "rtl");
    live.put_back_all().unwrap();
    assert_eq!((reads(live, "Alpha"), reads(live, "Yak")), ("auto", "ltr"));
}
#[test]
fn a_chapter_that_arrives_brings_its_choice_at_once() {
    let it = Shelves::new(&[("Alpha", &[1]), ("Beta", &[0])]);
    let live = it.live();
    turns(live, "Beta", "ltr");
    turns(live, "Alpha", "rtl");
    it.puts("Beta", 1);
    assert_eq!(reads(live, "Beta"), "rtl");
    let puts = wants(live, &[("Alpha", "down"), ("Beta", "rtl")]);
    let lines = live.listed(&puts).unwrap();
    yes(live, &puts).unwrap();
    let now = (reads(live, "Alpha"), reads(live, "Beta"));
    assert_eq!((lines, now), (vec!["“Alpha”: reads rtl → down".to_string()], ("down", "rtl")));
}

const FOLDERS: [&str; 3] = ["Alpha", "Mid", "Zed"];
const WAYS: [&str; 4] = ["auto", "ltr", "rtl", "down"];
type Turned = Vec<(usize, usize)>;
fn turned() -> impl Strategy<Value = Turned> {
    proptest::collection::vec((0..3usize, 0..4usize), 0..5)
}
fn named(turned: &Turned) -> Vec<(&'static str, &'static str)> {
    turned.iter().map(|(folder, way)| (FOLDERS[*folder], WAYS[*way])).collect()
}
fn all_read(shelf: &Shelf) -> Vec<&'static str> {
    FOLDERS.iter().map(|folder| if has(shelf, folder) { reads(shelf, folder) } else { "gone" }).collect()
}
fn has(shelf: &Shelf, folder: &str) -> bool {
    shelf.series_at(format!("{folder}/").as_bytes()).unwrap().is_some()
}
/// Something somebody does after they said yes: turns a folder, or puts a chapter in it, or takes one out.
type Since = (usize, u8, usize);
fn goes_on(it: &Shelves, since: &[Since]) {
    for (folder, what, which) in since {
        let folder = FOLDERS[*folder];
        match what {
            0 if has(it.live(), folder) => turns(it.live(), folder, WAYS[*which]),
            0 => {}
            1 => it.puts(folder, *which),
            _ => it.takes(folder, *which),
        }
    }
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    /// Whatever shares a chapter with whatever: the list is what happens, and undo puts it all back.
    #[test]
    fn the_list_is_what_happens(
        holds in proptest::collection::vec(proptest::sample::subsequence(vec![0usize, 1, 2, 3], 1..4), 3),
        late in proptest::collection::vec((0..3usize, 0..4usize), 0..3),
        first in turned(), then in turned(), script in turned(),
        since in proptest::collection::vec((0..3usize, 0..3u8, 0..4usize), 0..5), fast in any::<bool>()
    ) {
        let folders: Vec<(&str, &[usize])> = FOLDERS.into_iter().zip(holds.iter().map(Vec::as_slice)).collect();
        // The other one never has a script.
        let [it, other] = [(); 2].map(|()| {
            let it = Shelves::new(&folders);
            named(&first).iter().for_each(|(folder, way)| turns(it.live(), folder, way));
            // The first chapter can be another one by now, so the next choice is written somewhere else.
            late.iter().for_each(|(folder, chapter)| it.puts(FOLDERS[*folder], *chapter));
            named(&then).iter().for_each(|(folder, way)| turns(it.live(), folder, way));
            if fast {
                ahead(it.live());
            }
            it
        });
        let live = it.live();
        let was = all_read(live);
        let puts = wants(live, &named(&script));
        let lines = live.listed(&puts).unwrap();
        yes(live, &puts).unwrap();
        let now = all_read(live);
        let changed: BTreeSet<String> = (0..3).filter(|n| was[*n] != now[*n])
            .map(|n| format!("“{}”: reads {} → {}", FOLDERS[n], was[n], now[n])).collect();
        prop_assert_eq!(lines.len(), changed.len());
        prop_assert_eq!(lines.into_iter().collect::<BTreeSet<_>>(), changed);
        [&it, &other].iter().for_each(|it| goes_on(it, &since));
        let (yours, without) = (all_read(live), all_read(other.live()));
        let (_, left) = live.put_back_all().unwrap();
        let after = all_read(live);
        if since.is_empty() {
            prop_assert_eq!((&after, left), (&was, 0));
        }
        for n in 0..3 {
            let fine = after[n] == without[n] || (left > 0 && after[n] == yours[n]);
            prop_assert!(fine, "{}: {} after undo, {} before it, {} without a script", FOLDERS[n], after[n], yours[n], without[n]);
        }
    }
}
