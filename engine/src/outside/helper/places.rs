//! The places a helper has: the port each home keeps, and how many callers there can be at once.
use super::{super::random, lock};
use crate::{R, answers::now, disk};
use ferry_core::Print;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

const FILE: &str = "helper.json";
/// A home that hasn't been here for this long can lose its place to another.
pub(super) const GONE: u64 = 90 * 24 * 60 * 60;

fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of homes you help", |row| {
        let print = |name: &str| row[name].as_str().and_then(Print::read).is_some();
        print("secret") || print("home") && row["port"].is_u64() && row["seen"].is_u64()
    })
}
pub(super) fn change<T>(home: &Path, how: impl FnOnce(&mut Vec<Value>) -> R<T>) -> R<T> {
    let _turn = disk::turn(home, FILE)?;
    let mut all = rows(home)?;
    let done = how(&mut all)?;
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    Ok(done)
}
/// The one in the link. It stays the same until somebody asks for another.
pub(super) fn secret(home: &Path, new: bool) -> R<Print> {
    change(home, |all| {
        let old = all.iter().find_map(|row| Print::read(row["secret"].as_str()?));
        if let Some(old) = old.filter(|_| !new) {
            return Ok(old);
        }
        let made = Print::from_bytes(random()?);
        all.retain(|row| row.get("secret").is_none());
        all.push(json!({ "secret": made.to_string() }));
        Ok(made)
    })
}
/// The port a home had last time, or one that nobody has. It's known by what's made from its secret.
pub(super) fn port_for(home: &Path, who: Print, first: u16, homes: u16) -> R<Option<u16>> {
    change(home, |all| {
        let all_ours = first.saturating_add(1)..=first.saturating_add(homes);
        let port =
            |row: &Value| row["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| all_ours.contains(p));
        let mine = all.iter().find(|row| row["home"] == who.to_string()).and_then(port);
        let free = || all_ours.clone().find(|p| !all.iter().any(|row| port(row) == Some(*p)));
        let left = || {
            let long = |row: &&Value| now().saturating_sub(row["seen"].as_u64().unwrap_or(0)) > GONE;
            all.iter()
                .filter(long)
                .filter(|row| port(row).is_some())
                .min_by_key(|row| row["seen"].as_u64())
                .and_then(port)
        };
        let Some(found) = mine.or_else(free).or_else(left) else { return Ok(None) };
        all.retain(|row| row.get("secret").is_some() || (row["home"] != who.to_string() && port(row) != Some(found)));
        all.push(json!({ "home": who.to_string(), "port": found, "seen": now() }));
        Ok(Some(found))
    })
}

/// How many there are of something. Each one is given back when it's dropped.
#[derive(Default)]
pub(super) struct Count {
    all: AtomicUsize,
    pub(super) each: Mutex<HashMap<IpAddr, usize>>,
}
pub(super) struct One(Arc<Count>, IpAddr);
impl Count {
    pub(super) fn one(self: &Arc<Self>, who: IpAddr, most: usize, each: usize) -> Option<One> {
        let mut by = lock(&self.each);
        let theirs = by.get(&who).copied().unwrap_or(0);
        if theirs >= each || self.all.load(Ordering::Acquire) >= most {
            return None;
        }
        by.insert(who, theirs + 1);
        self.all.fetch_add(1, Ordering::AcqRel);
        Some(One(self.clone(), who))
    }
}
impl Drop for One {
    fn drop(&mut self) {
        let mut by = lock(&self.0.each);
        if let Some(n) = by.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                by.remove(&self.1);
            }
        }
        self.0.all.fetch_sub(1, Ordering::AcqRel);
    }
}
