//! How fast people can talk in a community you keep, so a raid slows down by itself. Nothing is lost: whatever has to wait
//! stays with its writer, and their Ferry sends it later.
use super::{dir, members};
use crate::{R, discussion::Refused, disk};
use ferry_core::PublicKey;
use ferry_discussion::Policy;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

const FILE: &str = "pace.json";
const HOUR: u64 = 60 * 60;
/// How long somebody counts as new, unless the host lets them speak before that.
const NEW: u64 = 7 * 24 * HOUR;
/// What one new member can say in an hour, and all of them together. Many links in the wrong hands are still one raid.
const EACH: usize = 20;
const TOGETHER: usize = 100;
/// How long everybody waits between comments once the host slows things down.
const GAP: u64 = 5 * 60;

/// Whether somebody is still new here. Whoever joined before that was written down isn't.
pub(super) fn is_new(all: &[Value], community: PublicKey, policy: &Policy, by: PublicKey, now: u64) -> bool {
    let since = members::known(all, community, by).0;
    !policy.can_review(by) && !policy.trusts(by) && since.is_some_and(|since| now.saturating_sub(since) < NEW)
}
/// Counts one more comment, or says that it has to wait. Only for whoever holds the community's turn.
pub(super) fn count(home: &Path, community: PublicKey, policy: &Policy, by: PublicKey, now: u64) -> R<()> {
    if policy.can_review(by) {
        return Ok(());
    }
    let at = dir(home, community).join(FILE);
    // It only holds the last hour, so one that can't be read starts again.
    let said = fs::read(&at).ok().and_then(|raw| serde_json::from_slice::<BTreeMap<String, Vec<u64>>>(&raw).ok());
    let mut said = said.unwrap_or_default();
    for times in said.values_mut() {
        // A clock that was put back never makes anybody wait for it.
        times.retain(|time| *time <= now && now - time < HOUR);
    }
    said.retain(|_, times| !times.is_empty());
    let all = members::rows(home)?;
    let new = |by| is_new(&all, community, policy, by, now);
    let mine = said.get(&by.to_string()).map_or(&[][..], Vec::as_slice);
    let soon = policy.slow() && mine.iter().any(|time| now - time < GAP);
    // A raid that was removed doesn't hold up whoever is left.
    let others =
        || said.iter().filter(|(who, _)| PublicKey::read(who).is_some_and(|who| new(who) && !policy.banned(who)));
    if soon || new(by) && (mine.len() >= EACH || others().map(|(_, times)| times.len()).sum::<usize>() >= TOGETHER) {
        return Err(Refused("slow").into());
    }
    let mine = said.entry(by.to_string()).or_default();
    mine.push(now);
    // Somebody who isn't new has no limit, and only their last one matters.
    let extra = mine.len().saturating_sub(EACH);
    mine.drain(..extra);
    disk::secret(&at, &serde_json::to_vec(&said)?)
}
