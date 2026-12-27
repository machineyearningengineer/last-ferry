//! Measure the local app engine on the disposable shelf from research/large-shelf.mjs.
use ferry_engine::{R, private::Private};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

fn ask(app: &Private, name: &str, args: Value) -> R<Value> {
    let Value::Object(map) = args else { return Err("Expected arguments".into()) };
    app.room().ask(name, &map)
}
fn report(name: &str, mut times: Vec<Duration>) {
    times.sort();
    let at = |n: usize| times[(times.len() * n).div_ceil(100) - 1].as_secs_f64() * 1000.;
    println!(
        "{name}: {} samples, ms p50 {:.2} p95 {:.2} p99 {:.2} worst {:.2}",
        times.len(),
        at(50),
        at(95),
        at(99),
        at(100)
    );
}
fn running(app: &Private) -> R<bool> {
    let state = ask(app, "looking", json!({}))?;
    if !state["why"].is_null() {
        return Err(state["why"].to_string().into());
    }
    Ok(state["on"] == true)
}
fn main() -> R<()> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("Give a fresh benchmark directory")?).canonicalize()?;
    let books = root.join("books");
    let count = fs::read_dir(&books)?.count();
    assert!(count > 0 && books.join("Volume 00000/Chapter 1.cbz").is_file());
    let home = root.join("home");
    fs::create_dir(&home)?;
    let mut app = Private::new(books.clone(), home.clone());
    let start = Instant::now();
    app.open("Benchmark")?;
    println!("Opened in {:?}", start.elapsed());
    let mut saves = vec![];
    let mut lists = vec![];
    let mut work = Value::Null;
    while running(&app)? {
        let now = Instant::now();
        let rows = ask(&app, "series", json!({"most":20}))?;
        lists.push(now.elapsed());
        if work.is_null() && rows["series"][0]["first"].is_string() {
            work = rows["series"][0]["first"].clone();
            println!("First readable chapter in {:?}", start.elapsed());
        }
        if !work.is_null() && running(&app)? {
            let page = saves.len() % 2 + 1;
            let now = Instant::now();
            ask(&app, "read", json!({"release":work,"page":page,"skipped":true}))?;
            saves.push(now.elapsed());
        }
        thread::sleep(Duration::from_millis(50));
    }
    println!("Index and signatures ready in {:?}", start.elapsed());
    if !lists.is_empty() {
        report("First screen during scan", lists);
    }
    let last = (saves.len() + 1) % 2 + 1;
    if !saves.is_empty() {
        report("Save during scan", saves)
    }
    drop(app);
    let mut app = Private::new(books, home);
    let start = Instant::now();
    app.open("Benchmark")?;
    let mut after = String::new();
    let mut titles = vec![];
    let mut late = String::new();
    loop {
        let rows = ask(&app, "series", json!({"most":20,"after":after}))?;
        if titles.is_empty() {
            println!("Reopen to first screen {:?}", start.elapsed())
        }
        let batch = rows["series"].as_array().ok_or("No series")?;
        if !batch.is_empty() {
            late = after.clone();
        }
        for s in batch {
            assert_eq!(s["chapters"], 100, "{s}");
            assert_eq!(s["here"], 100);
            titles.push(s["title"].as_str().ok_or("No name")?.to_owned());
        }
        let Some(next) = rows["next"].as_str() else { break };
        after = next.to_owned();
    }
    assert_eq!(titles.len(), count);
    for (i, t) in titles.iter().enumerate() {
        assert_eq!(*t, format!("Volume {i:05}"))
    }
    println!("Verified {count} series, {} chapters", count * 100);
    while running(&app)? {
        thread::sleep(Duration::from_millis(20))
    }
    println!("Reopen scan finished by {:?}", start.elapsed());
    if !work.is_null() {
        let saved = ask(&app, "reading", json!({}))?;
        assert_eq!(saved["series"][0]["now"]["release"], work);
        assert_eq!(saved["series"][0]["now"]["page"], last);
        println!("Verified the saved page after reopening");
    }
    let mut screens = vec![];
    let mut searches = vec![];
    for i in 0..100 {
        let title = &titles[(i * 997) % count];
        let now = Instant::now();
        let rows = ask(&app, "series", json!({"most":20,"after":late}))?;
        screens.push(now.elapsed());
        assert_eq!(
            rows["series"].as_array().and_then(|a| a.last()).ok_or("Missing last result")?["title"],
            *titles.last().ok_or("No titles")?
        );
        let now = Instant::now();
        let found = ask(&app, "find", json!({"words":title,"most":20}))?;
        searches.push(now.elapsed());
        assert_eq!(found["series"][0]["title"], *title);
    }
    report("Last screen", screens);
    report("Exact title", searches);
    Ok(())
}
