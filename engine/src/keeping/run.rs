//! Does what's written down: fetches each comic, one at a time, and notes how it went.
use super::{Jobs, live, waits};
use crate::{
    R,
    answers::{hex, many},
    copy::{self, Copier},
    fetch::Fail,
    keep::{self, Done, Keeper},
    scan::{self, Look},
    servers::{self, Server},
    sign,
    wanted::{Never, Wanted, wanted},
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashSet};

/// How many comics in a row may fail before the rest wait too. One bad file shouldn't hold up a series.
const BAD: usize = 2;
/// How many times something may be missing from the server before it's given up on. A server that's starting says that too.
pub(super) const MISSING: u64 = 6;

/// How it went with one of them.
enum End {
    /// Everything that can be kept is here. Says how many were left out because you removed them.
    Whole(usize),
    /// You paused it, or dropped it.
    Left,
    /// Some of it is worth trying again.
    Later(String),
}
/// Keeps everything that's waiting, one comic at a time. `between` runs after each, so nothing else waits for a whole
/// series. Says how many comics came.
pub(crate) fn carry_on(by: &Copier, between: &dyn Fn()) -> R<usize> {
    let (jobs, mut been, mut kept) = (Jobs::of(by.home, by.shelf), HashSet::new(), 0);
    let mut next = || -> R<Option<Value>> {
        Ok(jobs.all()?.into_iter().find(|row| waits(row) && been.insert(row["id"].to_string())))
    };
    let Some(mut row) = next()? else { return Ok(0) };
    {
        let turn = copy::turn(by.home, &by.shelf.root)?;
        let _ = turn.lock();
        copy::sweep(&by.shelf.root);
        scan::scan(by.shelf, Look::New, None)?;
        sign::refresh(by.shelf, by.home)?; // so what's here is known by its pages
    }
    loop {
        let (id, keys) = (row["id"].as_str().unwrap_or("").to_string(), servers::mark(by.home));
        match one(by, &jobs, &row, &mut kept, between) {
            Ok(End::Left) => {}
            // It stays on the list only if there's something to say.
            Ok(End::Whole(gone)) => jobs.change(|rows| {
                let quiet = |row: &Value| gone == 0 && row["odd"].as_array().is_none_or(Vec::is_empty);
                rows.retain(|row| row["id"] != id.as_str() || !quiet(row));
                if let Some(row) = rows.iter_mut().find(|row| row["id"] == id.as_str()) {
                    (row["over"], row["now"]) = (true.into(), Value::Null);
                    row["why"] = match gone {
                        0 => Value::Null,
                        n => format!(
                            "Left out {}, because you removed them. Keep one by itself to bring it back",
                            many(n as u64, "comic")
                        )
                        .into(),
                    };
                }
            })?,
            Ok(End::Later(why)) => jobs.tell(&id, json!({ "why": why }))?,
            Err(e) => {
                let shut = matches!(e.downcast_ref(), Some(Fail::Login));
                let gone = matches!(e.downcast_ref(), Some(Fail::Nothing)) && missing(&jobs, &id, "")?;
                jobs.tell(&id, json!({ "why": e.to_string(), "shut": shut, "over": gone || e.is::<Never>() }))?;
                // You may have connected it again while the old password was being turned away.
                if shut && servers::mark(by.home) != keys {
                    jobs.tell(&id, json!({ "why": null, "shut": null }))?;
                }
            }
        }
        match next()? {
            Some(more) => row = more,
            None => return Ok(kept),
        }
    }
}
/// Counts one more time that something wasn't there, and says whether to give up on it.
fn missing(jobs: &Jobs, id: &str, what: &str) -> R<bool> {
    jobs.change(|rows| {
        let Some(row) = rows.iter_mut().find(|row| row["id"] == id) else { return false };
        let times = row["missing"][what].as_u64().unwrap_or(0) + 1;
        if !row["missing"].is_object() {
            row["missing"] = json!({});
        }
        row["missing"][what] = times.into();
        times >= MISSING
    })
}
fn one(by: &Copier, jobs: &Jobs, row: &Value, kept: &mut usize, between: &dyn Fn()) -> R<End> {
    let (shelf, home, text) = (by.shelf, by.home, |name: &str| row[name].as_str());
    let (id, only) = (text("id").unwrap_or(""), text("book"));
    let lost = |_| Never("Ferry has lost its way to this. Find it on the server again, and keep it from there".into());
    // An unreadable server list is temporary. Keep the job available for a retry.
    let (server, spot) = Server::locate(Server::all(home)?, text("at").unwrap_or("")).map_err(lost)?;
    let (mut all, never) = wanted(&server, spot, only)?;
    // What went wrong last time goes last, so two bad ones can't keep the rest from ever being tried.
    let mut bad: Vec<String> = strings(&row["bad"]);
    all.sort_by_key(|book| bad.contains(&book.id));
    // One that arrived and couldn't be opened isn't fetched again.
    let mut odd: Vec<Value> =
        row["odd"].as_array().into_iter().flatten().filter(|o| o["id"].is_string()).cloned().collect();
    let told = |odd: &[Value]| -> Value {
        let never = never.iter().map(|(title, why)| json!({ "title": title, "why": why }));
        never.chain(odd.iter().cloned()).collect()
    };
    // The one that's arriving. You may stop it alone.
    let current = RefCell::new(String::new());
    let on = live::On(id);
    let go = || jobs.wants(id) && !jobs.skips(id, &current.borrow());
    jobs.tell(id, json!({ "all": all.len(), "why": null, "odd": told(&odd) }))?;
    let mut keeper = Keeper {
        shelf,
        server: &server,
        home,
        free: by.keep,
        say: by.say,
        one: only.is_some(),
        new: HashSet::new(),
        again: true,
        go: &go,
        far: &|part| on.far(part),
    };
    let (mut done, mut failed, mut why, mut known) = (Done::default(), 0, None, row["place"].is_string());
    for book in &all {
        if let Some(place) = keep::place(shelf, &server, &book.id)? {
            done.had += 1;
            if !known {
                known = true;
                jobs.tell(id, json!({ "place": hex(&place) }))?;
            }
            continue;
        }
        if odd.iter().any(|one| one["id"] == book.id.as_str()) {
            continue;
        }
        if !jobs.wants(id) {
            return Ok(End::Left);
        }
        if jobs.skips(id, &book.keep) {
            continue;
        }
        current.replace(book.keep.clone());
        on.start(&book.keep);
        jobs.tell(id, json!({ "now": book.title, "have": done.had + done.kept }))?;
        let mut leave = |why: String| {
            odd.push(json!({ "id": book.id, "keep": book.keep, "title": book.title, "why": why }));
            jobs.tell(id, json!({ "odd": told(&odd) }))
        };
        match fetch(by, &mut keeper, book, &mut done) {
            Ok(came) => {
                (failed, *kept) = (0, *kept + usize::from(came));
                match done.odd.pop() {
                    Some((_, why)) => leave(why)?,
                    None => live::land(&server, book),
                }
            }
            Err(e) if matches!(e.downcast_ref(), Some(Fail::Login)) => return Err(e),
            Err(_) if !jobs.wants(id) => return Ok(End::Left),
            // You stopped only this one.
            Err(_) if !go() => {}
            Err(e) if matches!(e.downcast_ref(), Some(Fail::Nothing)) && missing(jobs, id, &book.id)? => {
                leave(e.to_string())?;
            }
            Err(e) => {
                bad.retain(|one| *one != book.id);
                bad.push(book.id.clone());
                jobs.tell(id, json!({ "bad": bad }))?;
                failed += 1;
                if failed == BAD {
                    return Ok(End::Later(e.to_string()));
                }
                why.get_or_insert(format!("{}: {e}", book.title));
            }
        }
        if let Some(place) = done.places.values().next() {
            jobs.tell(id, json!({ "place": hex(place) }))?;
        }
        between();
    }
    jobs.tell(id, json!({ "have": done.had + done.kept }))?;
    Ok(why.map_or(End::Whole(done.gone), End::Later))
}
fn strings(all: &Value) -> Vec<String> {
    all.as_array().into_iter().flatten().filter_map(|one| one.as_str().map(str::to_string)).collect()
}
/// One comic, in this folder's turn. It's signed at once, so it can be opened while the rest arrive.
fn fetch(by: &Copier, keeper: &mut Keeper, book: &Wanted, done: &mut Done) -> R<bool> {
    let turn = copy::turn(by.home, &by.shelf.root)?;
    let _ = turn.lock();
    let before = done.kept;
    keeper.one(book, done)?;
    let came = done.kept > before;
    if came {
        sign::refresh(by.shelf, by.home)?;
    }
    Ok(came)
}
