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
    let mut draft = reading(4);
    draft["intent"] = json!("draft");
    draft["draft"] = json!("new unsent words");
    if let Ok(phase) = env::var(PHASE) {
        let home = env::current_dir()?;
        assert!(home.starts_with(env::temp_dir().canonicalize()?));
        assert!(home.file_name().is_some_and(|name| name.to_string_lossy().starts_with("ferry-shelf-")));
        let s = open(&home)?;
        if phase == "before" {
            let _pending = s.begin()?;
            save(&s, 1, 1, &draft)?;
            std::process::exit(41);
        }
        save(&s, 1, 1, &draft)?;
        std::process::exit(42);
    }
    let temp = Temp::new();
    let mut v1 = reading(1);
    v1["version"] = json!(1);
    let bytes = serde_json::to_vec_pretty(&v1)?;
    {
        let s = open(&temp.0)?;
        s.db.run(
            "insert into yours.checkpoint(shelf,window,revision,record) values(?,1,1,?)",
            params![s.folder(), bytes],
        )?;
    }
    for (phase, code, revision, expected) in [("before", 41, 1, reading(1)), ("after", 42, 2, draft)] {
        let status = Command::new(env::current_exe()?)
            .args(["--exact", NAME])
            .current_dir(&temp.0)
            .env(PHASE, phase)
            .status()?;
        assert_eq!(status.code(), Some(code));
        let s = open(&temp.0)?;
        let restored = load(&s, 1)?;
        let (_, current, previous) = raw(&s, 1)?;
        assert_eq!(if phase == "before" { current } else { previous }, Some(bytes.clone()));
        assert_eq!(restored["revision"], revision);
        assert_eq!(restored["record"], expected);
    }
    Ok(())
}
