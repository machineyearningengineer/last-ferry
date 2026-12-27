use super::*;
// Like the receipt test, leave the process without running connection destructors.
// Before commit we interrupt the SQLite update itself. After commit we run the full save.
#[test]
fn process_exit_on_either_side_of_commit_keeps_the_last_durable_window() -> R<()> {
    use std::{env, process::Command};
    const PHASE: &str = "FERRY_CHECKPOINT_TEST_PHASE";
    const NAME: &str =
        "shelf::checkpoint::tests::crash::process_exit_on_either_side_of_commit_keeps_the_last_durable_window";
    let open = |home: &Path| Shelf::open(home, Path::new("/books"));
    let mut preview = reading(2);
    preview["intent"] = json!("preview");
    let mut compare = reading(3);
    compare["intent"] = json!("compare");
    compare["secondary"] = json!({"release":"b".repeat(64), "place":"5"});
    let mut draft = reading(4);
    draft["intent"] = json!("draft");
    draft["draft"] = json!("unsent words. 雨");
    let mut edited = draft.clone();
    edited["draft"] = json!("later words. 雪");
    let views = [reading(1), preview, compare, draft];
    if let Ok(phase) = env::var(PHASE) {
        let home = env::current_dir()?;
        assert!(home.starts_with(env::temp_dir().canonicalize()?));
        assert!(home.file_name().is_some_and(|name| name.to_string_lossy().starts_with("ferry-shelf-")));
        let s = open(&home)?;
        return interrupt_writer(&s, &phase, &views, &edited);
    }
    let temp = Temp::new();
    let mut originals = Vec::new();
    {
        let s = open(&temp.0)?;
        for (index, mut v1) in views.iter().cloned().enumerate() {
            v1["version"] = json!(1);
            let bytes = serde_json::to_vec_pretty(&v1)?;
            s.db.run(
                "insert into yours.checkpoint(shelf,window,revision,record) values(?,?,1,?)",
                params![s.folder(), (index + 1) as i64, bytes],
            )?;
            originals.push(bytes);
        }
    }
    let interrupt = |phase: &str, code| -> R<Shelf> {
        let status = Command::new(env::current_exe()?)
            .args(["--exact", NAME])
            .current_dir(&temp.0)
            .env(PHASE, phase)
            .status()?;
        assert_eq!(status.code(), Some(code));
        open(&temp.0)
    };
    for (phase, code, prefix) in [("before", 41, 0), ("half", 41, 2), ("after", 42, views.len())] {
        let s = interrupt(phase, code)?;
        for (index, expected) in views.iter().enumerate() {
            let window = index + 1;
            let restored = load(&s, window)?;
            let (_, current, previous) = raw(&s, window)?;
            assert_eq!(restored["record"], *expected);
            if index < prefix {
                assert_eq!(restored["revision"], 2);
                assert_eq!(previous.as_ref(), Some(&originals[index]));
                let before = writes(&s)?;
                assert!(save(&s, window, 1, expected).is_err());
                assert_eq!(save(&s, window, 2, expected)?["revision"], 2);
                assert_eq!(writes(&s)?, before);
                assert_eq!(raw(&s, window)?.2, previous);
            } else {
                assert_eq!(restored["revision"], 1);
                assert_eq!(current.as_ref(), Some(&originals[index]));
                assert_eq!(previous, None);
            }
        }
    }

    // Keep using the upgraded draft. Each interruption must preserve the latest
    // acknowledged edit and its predecessor, or neither draft after a discard.
    let upgraded = raw(&open(&temp.0)?, 4)?;
    let s = interrupt("edit", 43)?;
    assert_eq!(raw(&s, 4)?, upgraded);
    assert_eq!(load(&s, 4)?["record"], views[3]);
    drop(s);
    let s = interrupt("discard", 44)?;
    assert_eq!(load(&s, 4)?["record"], edited);
    let saved = raw(&s, 4)?;
    assert_eq!(saved.0, 3);
    assert_eq!(saved.2, upgraded.1);
    assert!(save(&s, 4, 2, &views[3]).is_err());
    assert!(discard(&s, 4, 2).is_err());
    assert_eq!(raw(&s, 4)?, saved);
    drop(s);
    let s = interrupt("reopen", 45)?;
    assert_eq!(load(&s, 4)?["record"], Value::Null);
    assert!(save(&s, 4, 3, &edited).is_err());
    assert!(discard(&s, 4, 3).is_err());
    assert_eq!(raw(&s, 4)?, (4, None, None));
    assert_eq!(save(&s, 4, 4, &reading(9))?["revision"], 5);
    drop(s);
    let s = open(&temp.0)?;
    assert_eq!(load(&s, 4)?["record"], reading(9));
    assert_eq!(raw(&s, 4)?.2, None);
    Ok(())
}

fn interrupt_writer(s: &Shelf, phase: &str, views: &[Value], edited: &Value) -> R<()> {
    // Commit a prefix of independent window migrations. Force the remaining
    // SQLite statements to run, then exit without committing their transaction.
    let prefix = match phase {
        "before" => 0,
        "half" => 2,
        "after" => views.len(),
        "edit" => {
            let _pending = s.begin()?;
            assert_eq!(save(s, 4, 2, edited)?["revision"], 3);
            std::process::exit(43);
        }
        "discard" => {
            assert_eq!(save(s, 4, 2, edited)?["revision"], 3);
            let _pending = s.begin()?;
            assert_eq!(discard(s, 4, 3)?["revision"], 4);
            std::process::exit(44);
        }
        "reopen" => {
            assert_eq!(discard(s, 4, 3)?["revision"], 4);
            let _pending = s.begin()?;
            assert_eq!(save(s, 4, 4, &reading(9))?["revision"], 5);
            std::process::exit(45);
        }
        _ => return Err("unknown interruption".into()),
    };
    let mut pending = None;
    for (index, view) in views.iter().enumerate() {
        if index == prefix {
            pending = Some(s.begin()?);
        }
        let window = index + 1;
        let migrated = load(s, window)?;
        assert_eq!(migrated["record"], *view);
        let revision = migrated["revision"].as_u64().ok_or("no revision")?;
        assert_eq!(save(s, window, revision, view)?["revision"], 2);
    }
    std::process::exit(if pending.is_some() { 41 } else { 42 });
}
