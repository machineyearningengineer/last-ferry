use crate::{
    R,
    shelf::{
        Shelf,
        tests::{Temp, holds, stamp},
    },
};
use proptest::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};
use std::{path::Path, time::Instant};

fn picture(n: u8) -> Vec<u8> {
    let header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0";
    [&header[..], &[n; 99]].concat()
}

fn chapter(s: &Shelf, pages: &[u8]) -> R<()> {
    let folder = s.root.join("River/Chapter 1");
    std::fs::create_dir_all(&folder)?;
    for (i, n) in pages.iter().enumerate() {
        std::fs::write(folder.join(format!("{i}.png")), picture(*n))?;
    }
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    crate::sign::publish(s, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine")?;
    Ok(())
}

fn reading(page: usize) -> Value {
    json!({"version":2,"intent":"read","primary":{"release":"a".repeat(64),"place":page.to_string()}})
}

fn load(s: &Shelf, window: usize) -> R<Value> {
    s.window_state(&json!({"op":"load","window":window}).to_string())
}

fn save(s: &Shelf, window: usize, revision: u64, record: &Value) -> R<Value> {
    s.window_state(&json!({"op":"save","window":window,"revision":revision,"record":record}).to_string())
}

fn discard(s: &Shelf, window: usize, revision: u64) -> R<Value> {
    s.window_state(&json!({"op":"discard","window":window,"revision":revision}).to_string())
}

fn writes(s: &Shelf) -> R<i64> {
    s.db.one("select total_changes()", [], |r| r.get(0))?.ok_or_else(|| "no write count".into())
}

type Stored = (i64, Option<Vec<u8>>, Option<Vec<u8>>);
fn raw(s: &Shelf, window: usize) -> R<Stored> {
    let sql = "select revision, record, previous from yours.checkpoint where shelf = ? and window = ?";
    s.db.one(sql, params![s.folder(), window as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .ok_or_else(|| "no checkpoint".into())
}

#[test]
fn restoring_a_preview_never_moves_progress_or_substitutes_an_edition() -> R<()> {
    let temp = Temp::new();
    let s = &Shelf::open(&temp.0.join("home"), &temp.0.join("comics"))?;
    chapter(s, &[11, 12, 11])?;
    let release = s.works(&[], 1)?[0].release.ok_or("no release")?;
    let mut preview = reading(3);
    preview["intent"] = json!("preview");
    preview["primary"]["release"] = json!(release);
    preview["primary"]["selection"] = json!([0, 0, 5000, 5000]);
    let facts = s.facts()?;
    save(s, 1, 0, &preview)?;
    let restored = load(s, 1)?;
    assert_eq!(restored["available"], true);
    assert!(restored["caption"].as_str().is_some_and(|name| name.contains("River")));
    assert!(restored["record"].get("caption").is_none());
    assert_eq!(restored["record"], preview);
    assert_eq!(load(s, 1)?, restored);
    assert_eq!(s.facts()?, facts);
    let mut compare = reading(2);
    compare["intent"] = json!("compare");
    compare["primary"] = preview["primary"].clone();
    compare["secondary"] = reading(1)["primary"].clone();
    save(s, 2, 0, &compare)?;
    assert_eq!(load(s, 2)?["available"], false);
    let original = s.root.join("River/Chapter 1/2.png");
    let replacement = s.root.join("replacement.png");
    std::fs::copy(s.root.join("River/Chapter 1/1.png"), &replacement)?;
    std::fs::rename(replacement, &original)?;
    assert_eq!(load(s, 1)?["available"], false);
    std::fs::remove_file(original)?;
    assert_eq!(load(s, 1)?["available"], false);
    chapter(s, &[13, 11, 12])?;
    assert_ne!(s.works(&[], 1)?[0].release, Some(release));
    let missing = load(s, 1)?;
    assert_eq!(missing["available"], false);
    assert_eq!(missing["record"], restored["record"]);
    Ok(())
}

#[test]
fn an_interrupted_save_retains_the_acknowledged_draft_and_discard_blocks_stale_writers() -> R<()> {
    let temp = Temp::new();
    let s = Shelf::open(&temp.0, Path::new("/books"))?;
    let mut draft = reading(4);
    draft["intent"] = json!("draft");
    draft["draft"] = json!("private unsent words");
    let facts = s.facts()?;
    save(&s, 1, 0, &draft)?;
    let saved = raw(&s, 1)?;
    s.db.run(
        "create temp trigger cut before update on yours.checkpoint begin select raise(abort, 'interrupted'); end",
        [],
    )?;
    assert!(save(&s, 1, 1, &reading(6)).is_err());
    assert_eq!(raw(&s, 1)?, saved);
    s.db.run("drop trigger cut", [])?;
    drop(s);
    let reopened = Shelf::open(&temp.0, Path::new("/books"))?;
    let stale = reopened.again(&temp.0)?;
    assert_eq!(load(&reopened, 1)?["record"]["draft"], draft["draft"]);
    assert_eq!(load(&stale, 1)?["revision"], 1);
    discard(&reopened, 1, 1)?;
    assert!(save(&stale, 1, 1, &draft).is_err());
    assert!(discard(&stale, 1, 1).is_err());
    assert_eq!(raw(&reopened, 1)?, (2, None, None));
    assert_eq!(reopened.facts()?, facts);
    assert_eq!(Shelf::open(&temp.0, Path::new("/other"))?.window_state(r#"{"op":"load","window":1}"#)?["revision"], 0);
    Ok(())
}

#[test]
fn future_and_damaged_records_cannot_be_overwritten_by_an_older_reader() -> R<()> {
    let temp = Temp::new();
    let s = Shelf::open(&temp.0, Path::new("/books"))?;
    let mut future = reading(2);
    future["version"] = json!(3);
    future["new"] = json!("keep exactly");
    let sql = "insert into yours.checkpoint(shelf, window, revision, record) values (?, ?, 7, ?)";
    let mut extension = reading(3);
    extension["unknownOptional"] = json!(true);
    // Even the bounded prefix is valid JSON. One byte past the limit must still cause refusal.
    let mut oversized = serde_json::to_vec(&reading(1))?;
    oversized.resize(ferry_continuation::MAX_BYTES * 10, b' ');
    for (n, bytes) in
        [serde_json::to_vec_pretty(&future)?, serde_json::to_vec(&extension)?, vec![0xff], b"{".to_vec(), oversized]
            .into_iter()
            .enumerate()
    {
        let w = n + 1;
        s.db.run(sql, params![s.folder(), w as i64, bytes])?;
        let before = writes(&s)?;
        assert!(load(&s, w).is_err());
        assert!(save(&s, w, 7, &reading(1)).is_err());
        assert!(discard(&s, w, 7).is_err());
        assert_eq!(writes(&s)?, before);
        assert_eq!(raw(&s, w)?, (7, Some(bytes), None));
    }
    Ok(())
}

#[test]
fn reading_an_old_checkpoint_is_pure_and_an_explicit_upgrade_keeps_the_original() -> R<()> {
    let temp = Temp::new();
    let s = Shelf::open(&temp.0, Path::new("/books"))?;
    let mut v1 = reading(2);
    v1["version"] = json!(1);
    let original = serde_json::to_vec_pretty(&v1)?;
    let sql = "insert into yours.checkpoint(shelf, window, revision, record) values (?, 1, 1, ?)";
    s.db.run(sql, params![s.folder(), original])?;
    let before = writes(&s)?;
    let migrated = load(&s, 1)?;
    assert_eq!(migrated["record"]["version"], 2);
    assert_eq!(migrated["record"]["primary"], v1["primary"]);
    assert_eq!(load(&s, 1)?, migrated);
    assert_eq!(writes(&s)?, before);
    save(&s, 1, 1, &reading(3))?;
    assert_eq!(raw(&s, 1)?.2, Some(original));
    Ok(())
}

#[test]
fn interleaved_saves_and_closures_match_two_independent_revision_counters() {
    proptest!(ProptestConfig::with_cases(24), |(trace in prop::collection::vec((0usize..2,0usize..2,0u8..5), 2..40))| {
        let t = Temp::new();
        let open = || Shelf::open(&t.0, Path::new("/comics")).unwrap();
        let mut handles = [open(), open()];
        let mut seen = [[0u64; 2]; 2];
        let mut expected = [(0u64, Value::Null), (0u64, Value::Null)];
        for (writer, index, action) in trace {
            let window = index + 1;
            let (revision, record) = &mut expected[index];
            let known = &mut seen[writer][index];
            if action == 0 {
                handles[writer] = open();
                *known = load(&handles[writer], window).unwrap()["revision"].as_u64().unwrap();
            } else {
                let remove = action == 1 && !record.is_null();
                let next = if remove { Value::Null } else { reading(usize::from(action)) };
                let result = if remove { discard(&handles[writer], window, *known) }
                    else { save(&handles[writer], window, *known, &next) };
                if *known != *revision {
                    prop_assert!(result.is_err());
                } else {
                    if *record != next {
                        *revision += 1;
                        *record = next;
                    }
                    prop_assert_eq!(&result.unwrap()["revision"], &json!(*revision));
                    *known = *revision;
                }
            }
            for (i, (rev, wanted)) in expected.iter().enumerate() {
                let found = load(&handles[1-writer], i+1).unwrap();
                prop_assert_eq!(&found["revision"], &json!(rev));
                prop_assert_eq!(&found["record"], wanted);
            }
        }
    });
}

#[test]
fn repeated_restoration_and_identical_saves_cost_zero_writes_on_a_large_shelf() -> R<()> {
    let temp = Temp::new();
    let s = &Shelf::open(&temp.0.join("home"), &temp.0.join("comics"))?;
    chapter(s, &[71, 72, 73])?;
    let release = s.works(&[], 1)?[0].release.ok_or("no release")?;
    let mut record = reading(2);
    record["primary"]["release"] = json!(release);
    save(s, 32, 0, &record)?;
    let request = r#"{"op":"load","window":32}"#;
    let cost = || -> R<_> {
        let (opened, work) = crate::shelf::db::performance::reads(|| s.window_state(request))?;
        assert_eq!(opened["available"], true);
        assert_eq!(opened["record"], record);
        let [calls, steps, rows, scans] = work;
        eprintln!("{calls} statements, {steps} SQLite steps, {rows} result rows, {scans} full scan steps");
        assert!(calls > 0 && steps > 0 && rows > 0);
        assert_eq!(scans, 0);
        Ok(work)
    };
    let small = cost()?;
    let change = s.begin()?;
    for n in 1..1200u32 {
        let path = s.root.join(format!("Series {}/Chapter {}.cbz", n / 20, n % 20));
        s.save(Path::new(&path), stamp(n.into()), &holds(&[n + 1000, n + 3000]))?;
    }
    change.commit()?;
    let before = writes(s)?;
    let large = cost()?;
    assert_eq!([large[0], large[2]], [small[0], small[2]]);
    assert!(large[1] <= small[1] + 50, "restore grew with unrelated chapters");
    let mut durations = Vec::new();
    for _ in 0..200 {
        let from = Instant::now();
        let opened = s.window_state(request)?;
        durations.push(from.elapsed());
        assert_eq!(opened["available"], true);
        assert_eq!(opened["record"], record);
        assert_eq!(save(s, 32, 1, &record)?["revision"], 1);
    }
    durations.sort_unstable();
    let changed = writes(s)? - before;
    eprintln!("1,200 works, 200 warm restores, p95 {:?}, {changed} writes including identical saves", durations[189]);
    assert_eq!(changed, 0);
    Ok(())
}

mod crash;
mod identity;
mod sync;

#[test]
fn previews_are_recipient_specific_and_never_include_private_text_or_cause_writes() -> R<()> {
    let temp = Temp::new();
    let s = Shelf::open(&temp.0, Path::new("/books"))?;
    let mut draft = reading(2);
    draft["intent"] = json!("draft");
    draft["draft"] = json!("/private/book.cbz token=canary search words quoted passage");
    let recipient = "b".repeat(64);
    let request =
        |rev, recipient: &str| json!({"op":"preview","window":1,"revision":rev,"recipient":recipient}).to_string();
    save(&s, 1, 0, &draft)?;
    let expected = json!({"primary":draft["primary"],"version":1,"recipient":recipient});
    let before = writes(&s)?;
    assert_eq!(s.window_state(&request(1, &recipient))?, expected);
    assert_ne!(s.window_state(&request(1, &"c".repeat(64)))?, expected);
    assert_eq!(writes(&s)?, before);
    draft["draft"] = json!("different private note");
    save(&s, 1, 1, &draft)?;
    assert!(s.window_state(&request(1, &recipient)).is_err());
    assert_eq!(s.window_state(&request(2, &recipient))?, expected);
    let before = writes(&s)?;
    for invalid in [
        json!(["discard", 1, 2, null, null]),
        json!(["load", 1, null, null, null]),
        json!({"op":"discard","window":1}),
        json!({"op":"save","window":1,"record":draft}),
        json!({"op":"load","window":1,"post":true}),
        json!({"op":"load","window":0}),
        json!({"op":"load","window":33}),
        json!({"op":"preview","window":1,"revision":2}),
        json!({"op":"save","window":1,"revision":2,"record":"X".repeat(17000)}),
    ] {
        assert!(s.window_state(&invalid.to_string()).is_err());
    }
    assert_eq!(writes(&s)?, before);
    assert_eq!(load(&s, 1)?["record"], draft);
    Ok(())
}

#[test]
fn compare_checks_both_ends_of_an_archive_and_refuses_a_page_past_the_end() -> R<()> {
    let temp = Temp::new();
    let s = &Shelf::open(&temp.0.join("home"), &temp.0.join("comics"))?;
    std::fs::create_dir_all(&s.root)?;
    let mut pack = ferry_core::archive::Writer::default();
    let mut bytes = vec![];
    for n in 1..=100 {
        let page = picture(n);
        bytes.extend(pack.add(&format!("{n:03}.png"), &page)?);
        bytes.extend(page);
    }
    bytes.extend(pack.finish()?);
    std::fs::write(s.root.join("River.cbz"), bytes)?;
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    crate::sign::publish(s, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine")?;
    let release = s.works(&[], 1)?[0].release.ok_or("no release")?;
    let mut compare = json!({"intent":"compare","version":2,
        "primary":{"release":release,"place":"1"},"secondary":{"release":release,"place":"100"}});
    save(s, 1, 0, &compare)?;
    assert_eq!(load(s, 1)?["available"], true);
    compare["secondary"]["place"] = json!("101");
    save(s, 1, 1, &compare)?;
    let missing = load(s, 1)?;
    assert_eq!(missing["available"], false);
    assert_eq!(missing["record"], compare);
    Ok(())
}
