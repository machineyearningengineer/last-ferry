//! Prepare a disposable signed shelf, then measure Room::checkpoint in a separate process.
use ferry_engine::{R, private::Private};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

fn main() -> R<()> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("Give the benchmark directory")?).canonicalize()?;
    let books = root.join("books");
    let home = root.join("restore-home");
    let sample = root.join("restore-sample.json");
    let mut app = Private::new(books.clone(), home.clone());
    let room = app.room();
    if let Some(mode) = args.next() {
        if mode != "--prepare"
            || args.next().is_some()
            || sample.exists()
            || !books.join("Volume 00000/Chapter 1.cbz").is_file()
        {
            return Err("Use --prepare with fresh research/large-shelf.mjs output".into());
        }
        fs::create_dir(home)?;
        app.open("Window benchmark")?;
        let ask = |name: &str, args: Value| room.ask(name, args.as_object().ok_or("Expected arguments")?);
        loop {
            let state = ask("looking", json!({}))?;
            if !state["why"].is_null() {
                return Err(state["why"].to_string().into());
            }
            if state["on"] == false {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let mut after = String::new();
        let mut series = 0;
        let mut release = None;
        loop {
            let rows = ask("series", json!({"most":20,"after":after}))?;
            for row in rows["series"].as_array().ok_or("Missing series")? {
                assert_eq!(row["here"], 100);
                series += 1;
                release = Some(row["first"].clone());
            }
            let Some(next) = rows["next"].as_str() else { break };
            after = next.to_owned();
        }
        assert_eq!(series, fs::read_dir(&books)?.count());
        let record = json!({"version":2,"intent":"read","primary":{"release":release,"place":"2"}});
        let request = json!({"op":"save","window":32,"revision":0,"record":record});
        let saved = room.checkpoint(&request.to_string())?;
        assert_eq!(saved["available"], true);
        fs::write(sample, serde_json::to_vec(&saved)?)?;
        println!("Prepared {} local chapters", series * 100);
        return Ok(());
    }
    // No app.open, background scan, fixture creation or loopback listener in the measured process.
    let expected: Value = serde_json::from_slice(&fs::read(sample)?)?;
    assert_eq!(expected["available"], true);
    let mut times = Vec::with_capacity(200);
    for n in 0..=200 {
        let start = Instant::now();
        let restored = room.checkpoint(r#"{"op":"load","window":32}"#)?;
        let elapsed = start.elapsed();
        assert_eq!(restored, expected);
        if n == 0 {
            println!("First load {elapsed:?}");
        } else {
            times.push(elapsed);
        }
    }
    times.sort_unstable();
    println!("200 more loads, p95 {:?}, worst {:?}", times[189], times[199]);
    Ok(())
}
