//! Count the work for a whole operation. A thousand cheap indexed queries can each pass fair() and still stall a reader.
use super::{Statement, StatementStatus};
use crate::{
    R, scan,
    shelf::{
        Shelf, Stamp,
        tests::{Temp, holds, stamp},
    },
};
use std::{cell::Cell, fs, path::Path};

thread_local! {
    static ROWS: Cell<(usize, i32)> = const { Cell::new((0, 0)) };
    static WORK: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
}

pub(super) fn count(ask: &Statement<'_>, rows: usize) {
    let (returned, scans) = ROWS.get();
    ROWS.set((returned + rows, scans + ask.get_status(StatementStatus::FullscanStep)));
    let steps = ask.reset_status(StatementStatus::VmStep);
    let (calls, total) = WORK.get();
    WORK.set((calls + 1, total + steps as u64));
}

/// Result rows alone miss a scan or a long walk through an index. Count both kinds of work.
pub(in crate::shelf) fn reads<T>(run: impl FnOnce() -> R<T>) -> R<(T, [u64; 4])> {
    WORK.set((0, 0));
    ROWS.set((0, 0));
    let value = run()?;
    let (calls, steps) = WORK.get();
    let (rows, scans) = ROWS.get();
    Ok((value, [calls, steps, rows as u64, scans as u64]))
}

fn measure(shelf: &Shelf, name: &str, run: impl FnOnce() -> R<()>) -> R<[u64; 3]> {
    let db = shelf.db.it()?;
    let before = db.total_changes();
    WORK.set((0, 0));
    run()?;
    let (calls, steps) = WORK.get();
    assert!(calls > 0 && steps > 0, "{name}: no SQLite work counted");
    let writes = db.total_changes() - before;
    eprintln!("{name}: {calls} statements, {steps} SQLite steps, {writes} row changes");
    Ok([calls, steps, writes])
}

#[test]
fn an_unplugged_folder_skips_the_reading_history() -> R<()> {
    for size in [40_u32, 1280] {
        let t = Temp::new();
        let root = t.0.join("books");
        fs::create_dir_all(&root)?;
        let shelf = Shelf::open(&t.0, &root)?;
        crate::ours::secret(&t.0, false)?;
        let folder = t.0.join("notes");
        shelf.set("notes", &folder.to_string_lossy())?;
        let facts: Vec<_> = (0..size)
            .map(|n| crate::shelf::Fact {
                about: ferry_core::Print::of(&n.to_le_bytes()).as_bytes().into(),
                what: "place".into(),
                spot: 0,
                value: "123".into(),
                at: 1_800_000_000_000,
            })
            .collect();
        assert_eq!(shelf.hear(&facts)?, facts.len());
        let sync = || crate::devices::once(&shelf, &t.0, None);
        sync()?;
        let [_, steps, _] = measure(&shelf, "unplugged folder", sync)?;
        assert!(steps <= 500, "{size} facts took {steps} SQLite steps");
        assert!(!folder.exists());
        fs::create_dir(&folder)?;
        sync()?;
        let ours = crate::ours::ours(&t.0)?.ok_or("missing pairing")?;
        let other = Shelf::open(&t.0.join("other"), &root)?;
        ours.swap(&other, &mut crate::ours::Folder::new(folder))?;
        assert_eq!(other.facts()?, shelf.facts()?);
    }
    Ok(())
}

fn sample(works: u32) -> R<[[u64; 3]; 4]> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
    let change = shelf.begin()?;
    for n in 0..works {
        let at = format!("/comics/Series {}/Chapter {}.cbz", n / 8, n % 8);
        shelf.save(Path::new(&at), stamp(n.into()), &holds(&[2 * n, 2 * n + 1]))?;
    }
    change.commit()?;
    eprintln!("{works} chapters");
    let book = shelf.works(&[], 1)?.remove(0);
    let pages = shelf.pages_of(book.id)?;
    shelf.recall(book.id, &crate::shelf::same(pages.iter().map(|p| p.print)))?;
    let book = shelf.works(&[], 1)?.remove(0);
    Ok([
        measure(&shelf, "first screen", || {
            assert_eq!(shelf.series(&[], 5)?.len(), 5);
            assert_eq!(shelf.works(&[], 20)?.len(), 20);
            Ok(())
        })?,
        measure(&shelf, "one chapter", || {
            assert_eq!(shelf.pages_of(book.id)?.len(), 2);
            Ok(())
        })?,
        measure(&shelf, "save page", || {
            assert_eq!(shelf.read_to(&book, 1, false)?.page, Some(1));
            Ok(())
        })?,
        measure(&shelf, "bookmark", || {
            shelf.mark(&book, 2, false)?;
            assert_eq!(shelf.marks_in(&book)?, [2]);
            Ok(())
        })?,
    ])
}

#[test]
fn unrelated_series_cannot_multiply_the_cost_of_reading() -> R<()> {
    let small = sample(40)?;
    let large = sample(1280)?;
    // Leave room for SQLite versions to differ. A fixed cost can regress on both shelves at once.
    let limits = [
        ("first screen", [10, 2500, 0]),
        ("one chapter", [2, 100, 0]),
        ("save page", [14, 1200, 8]),
        ("bookmark", [12, 600, 3]),
    ];
    for (((name, limit), before), after) in limits.into_iter().zip(small).zip(large) {
        check(name, limit, before, after);
    }
    Ok(())
}

#[test]
fn adding_one_chapter_reads_one_and_leaves_old_pages_in_place() -> R<()> {
    let t = Temp::new();
    let root = t.0.join("books");
    fs::create_dir_all(&root)?;
    let shelf = Shelf::open(&t.0.join("data"), &root)?;
    let change = shelf.begin()?;
    for n in 0..64 {
        let at = root.join(format!("{n}.cbz"));
        fs::write(&at, [])?;
        shelf.save(&at, Stamp::of(&fs::metadata(&at)?), &holds(&[n]))?;
    }
    change.commit()?;
    let db = shelf.db.it()?;
    db.execute_batch("create temp trigger untouched before delete on page begin select raise(abort, 'rewrote an unchanged page'); end;")?;
    for expected in [0, 1] {
        if expected == 1 {
            fs::write(root.join("new.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0")?;
        }
        let report = scan::scan(&shelf, scan::Look::New, Some(1))?;
        assert_eq!((report.read, report.missed, report.gone), (expected, 0, 0));
        assert_eq!(shelf.total()?.pages, 64 + expected as u64);
    }
    Ok(())
}

fn check(name: &str, limit: [u64; 3], before: [u64; 3], after: [u64; 3]) {
    let units = ["statements", "SQLite steps", "row changes"];
    for (((unit, cap), a), b) in units.into_iter().zip(limit).zip(before).zip(after) {
        assert!(b <= a * 2, "{name}: 32 times as many chapters took {b} {unit}, up from {a}. Check loops and indexes.");
        assert!(a.max(b) <= cap, "{name}: {a} and {b} {unit}, limit {cap}. Check loops and indexes.");
    }
}

fn fill(shelf: &Shelf, works: u32) -> R<()> {
    let change = shelf.begin()?;
    for n in 1..=works {
        let at = format!("/comics/Story/Chapter {n}.cbz");
        shelf.save(Path::new(&at), stamp(n.into()), &holds(&[2 * n, 2 * n + 1]))?;
    }
    change.commit()
}

#[test]
fn opening_a_chapter_costs_the_same_in_a_long_series() -> R<()> {
    let sample = |works| -> R<_> {
        let t = Temp::new();
        let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
        fill(&shelf, works)?;
        let book = shelf.works(&[], 1)?.remove(0);
        let open = |way: &str| {
            measure(&shelf, way, || {
                let chapter = crate::reading::chapter(&shelf, &book)?;
                assert_eq!(chapter["way"], way);
                assert_eq!(chapter["pages"].as_array().map(Vec::len), Some(2));
                assert!(chapter["after"].is_object());
                Ok(())
            })
        };
        let plain = open("ltr")?;
        shelf.db.run("update work set leftward = 1 where id = (select max(id) from work)", [])?;
        let late = open("rtl")?;
        shelf.db.run("update work set leftward = 0, lang = 'ja' where id = (select max(id) from work)", [])?;
        Ok([plain, late, open("rtl")?])
    };
    let cases = ["left to right", "last chapter reads right to left", "last chapter in Japanese"];
    for ((name, small), large) in cases.into_iter().zip(sample(40)?).zip(sample(1280)?) {
        check(name, [20, 1200, 0], small, large);
    }
    Ok(())
}

#[test]
fn remembered_skips_chapters_that_cannot_change_the_match() -> R<()> {
    use crate::entry::tests::Home;
    use serde_json::json;

    let home = Home::new("remembered-cost");
    home.put("Garden/1.cbz", 1);
    let garden = &home.series()["Garden"];
    home.ask("remember", json!({"title": "Garden", "series": garden}))?;
    let shelf = Shelf::open(&home.0.join("home"), &home.0.join("comics").canonicalize()?)?;
    let read = |matched| -> R<u64> {
        // The action opens its own connection. Count instructions across both.
        WORK.set((0, 0));
        let out = home.ask("remembered", json!({}))?;
        let series = &out["remembered"][0]["series"];
        if matched {
            assert_eq!(series[0]["id"], *garden);
        } else {
            assert_eq!(*series, json!([]));
        }
        let (calls, steps) = WORK.get();
        eprintln!("remembered: {calls} statements, {steps} SQLite steps");
        assert!(steps > 0);
        Ok(steps)
    };
    let before = read(true)?;
    // More files in the same series, with no new facts pointing at the entry.
    shelf.db.run(
        "with recursive t(i) as (values(1) union all select i+1 from t where i < 1280)
         insert into work(place, spot, part, title, same)
         select cast(i as blob), x'ff', series.id, 'New', randomblob(32) from t cross join series",
        [],
    )?;
    let named = read(true)?;
    // A different name and one chapter elsewhere. Two distinct chapters here rule out a majority.
    shelf.db.run("update series set title = 'Other'", [])?;
    shelf.db.run(
        "insert into yours.fact select zeroblob(32), 'is', spot, '1', 1 from yours.fact where what = 'is' limit 1",
        [],
    )?;
    for after in [named, read(false)?] {
        assert!(after <= before * 2, "SQLite steps grew from {before} to {after}");
    }
    Ok(())
}

#[test]
fn a_skipped_tree_costs_no_queries_and_recovers_in_two_looks() -> R<()> {
    for count in [10, 1000] {
        let t = Temp::new();
        let root = t.0.join("books");
        let parent = root.join("series");
        let dir = parent.join("volume");
        fs::create_dir_all(&dir)?;
        let shelf = Shelf::open(&t.0.join("data"), &root)?;
        let change = shelf.begin()?;
        for n in 0..count {
            let at = dir.join(format!("{n}.cbz"));
            fs::write(&at, [])?;
            shelf.save(&at, Stamp::of(&fs::metadata(&at)?), &holds(&[n]))?;
        }
        change.commit()?;
        let mut dirs = scan::Folders::default();
        let empty = scan::Changes::new();
        assert_eq!(dirs.changes(&shelf, &empty, true)?, empty);
        let gone = dir.join("0.cbz");
        fs::remove_file(&gone)?;
        dirs.changed(&dir);
        let first = dirs.changes(&shelf, &empty, false)?;
        assert_eq!(first, scan::Changes::from([(gone.clone(), None)]));
        dirs.changed(&parent);
        dirs.blocked = Some(parent.clone());
        WORK.set((0, 0));
        let gap = dirs.changes(&shelf, &first, false)?;
        let blocked = WORK.get().0;
        assert_eq!(gap, empty);
        WORK.set((0, 0));
        assert_eq!(dirs.changes(&shelf, &gap, false)?, empty);
        assert_eq!(WORK.get().0, 0);
        dirs.blocked = None;
        WORK.set((0, 0));
        let back = dirs.changes(&shelf, &gap, false)?;
        let recovery = WORK.get().0;
        WORK.set((0, 0));
        let again = dirs.changes(&shelf, &back, false)?;
        let confirm = WORK.get().0;
        eprintln!("{count} files: {blocked} blocked, {recovery} recovery, {confirm} confirmation");
        assert_eq!(blocked, 0);
        assert_eq!(recovery, 1);
        assert_eq!(back, first);
        assert_eq!(crate::watch::settled(&gap, &back), empty);
        assert_eq!(crate::watch::settled(&back, &again), first);

        // Another writer indexed the deletion during a second gap. Only a new deletion remains.
        dirs.changed(&parent);
        dirs.blocked = Some(parent);
        assert_eq!(dirs.changes(&shelf, &again, false)?, empty);
        shelf.forget(&gone)?;
        let other = dir.join("1.cbz");
        fs::remove_file(&other)?;
        dirs.blocked = None;
        assert_eq!(dirs.changes(&shelf, &empty, false)?, scan::Changes::from([(other, None)]));
    }
    Ok(())
}
