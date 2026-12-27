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
    let views = [reading(1), preview, compare, draft];
    let upgrade = |s: &Shelf| -> R<()> {
        for (index, view) in views.iter().enumerate() {
            let window = index + 1;
            let migrated = load(s, window)?;
            assert_eq!(migrated["record"], *view);
            save(s, window, 1, &migrated["record"])?;
        }
        Ok(())
    };
    if let Ok(phase) = env::var(PHASE) {
        let home = env::current_dir()?;
        assert!(home.starts_with(env::temp_dir().canonicalize()?));
        assert!(home.file_name().is_some_and(|name| name.to_string_lossy().starts_with("ferry-shelf-")));
        let s = open(&home)?;
        if phase == "before" {
            let _pending = s.begin()?;
            upgrade(&s)?;
            std::process::exit(41);
        }
        upgrade(&s)?;
        std::process::exit(42);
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
    for (phase, code, revision) in [("before", 41, 1), ("after", 42, 2)] {
        let status = Command::new(env::current_exe()?)
            .args(["--exact", NAME])
            .current_dir(&temp.0)
            .env(PHASE, phase)
            .status()?;
        assert_eq!(status.code(), Some(code));
        let s = open(&temp.0)?;
        for (index, expected) in views.iter().enumerate() {
            let window = index + 1;
            let restored = load(&s, window)?;
            let (_, current, previous) = raw(&s, window)?;
            let old = if phase == "before" { current } else { previous };
            assert_eq!(old.as_ref(), Some(&originals[index]));
            assert_eq!(restored["revision"], revision);
            assert_eq!(restored["record"], *expected);
            if phase == "after" {
                let before = writes(&s)?;
                assert!(save(&s, window, 1, expected).is_err());
                assert_eq!(save(&s, window, 2, expected)?["revision"], 2);
                assert_eq!(writes(&s)?, before);
                assert_eq!(raw(&s, window)?.2.as_ref(), Some(&originals[index]));
            }
        }
    }
    Ok(())
}
