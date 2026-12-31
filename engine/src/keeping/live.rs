//! What's happening this moment, for an app that's watching. None of it is worth writing down: what's here is looked up in
//! the folder, and a comic that was cut off starts again.
use super::called;
use crate::{R, keep, servers::Server, shelf::Shelf, wanted::Wanted};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// How many finished comics to remember. They only matter until the app has asked the server's page again.
const LANDED: usize = 2000;

struct Landed {
    server: String,
    book: String,
    keep: String,
}
#[derive(Default)]
struct Live {
    /// The comic each job is on, and how much of it is here.
    now: Option<HashMap<String, (String, Option<f64>)>>,
    landed: Vec<Landed>,
}
static LIVE: Mutex<Live> = Mutex::new(Live { now: None, landed: vec![] });
fn live() -> MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What this job is on. It's on nothing once this is dropped.
pub(super) struct On<'a>(pub(super) &'a str);
impl On<'_> {
    pub(super) fn start(&self, keep: &str) {
        live().now.get_or_insert_default().insert(self.0.into(), (keep.into(), None));
    }
    pub(super) fn far(&self, part: Option<f64>) {
        if let Some(now) = live().now.get_or_insert_default().get_mut(self.0) {
            now.1 = part;
        }
    }
}
impl Drop for On<'_> {
    fn drop(&mut self) {
        live().now.get_or_insert_default().remove(self.0);
    }
}
/// The comic a job is on, and how much of it is here, from 0 to 1. Nothing for how much, if nobody can tell.
pub(super) fn now(job: &str) -> (Value, Value) {
    match live().now.get_or_insert_default().get(job) {
        Some((keep, part)) => (json!(keep), json!(part)),
        None => (Value::Null, Value::Null),
    }
}
pub(super) fn land(server: &Server, book: &Wanted) {
    let landed = &mut live().landed;
    landed.retain(|one| one.keep != book.keep);
    if landed.len() >= LANDED {
        landed.remove(0);
    }
    landed.push(Landed { server: server.id.clone(), book: book.id.clone(), keep: book.keep.clone() });
}
/// What arrived since Ferry started and is still here, by what it was known by on its way.
pub(crate) fn landed(home: &Path, shelf: &Shelf) -> R<Vec<String>> {
    let all: Vec<_> = live().landed.iter().map(|l| (l.server.clone(), l.book.clone(), l.keep.clone())).collect();
    if all.is_empty() {
        return Ok(vec![]);
    }
    let servers = Server::all(home)?;
    let mut here = vec![];
    for (server, book, keep) in all {
        let Some(server) = servers.iter().find(|one| one.id == server) else { continue };
        if keep::has(shelf, server, &book)? == Some(true) {
            here.push(keep);
        }
    }
    Ok(here)
}
/// Everything on its way to one series, whether you asked for all of it or for one comic at a time.
pub(super) fn group(row: &Value) -> String {
    let word = |name: &str| row[name].as_str().unwrap_or("");
    called(&format!("{} {}", word("server"), word("title")), None).replacen("keep-", "of-", 1)
}
