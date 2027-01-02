//! Counts what's been sent today against the most you said guests may have.
use super::{Site, lock};
use crate::{
    answers,
    limit::{self, Day},
};
use std::net::IpAddr;

impl Site {
    /// Whether there's enough of the day left to send them this. With no `who` it isn't counted.
    pub(super) fn may_send(&self, who: Option<IpAddr>, n: u64) -> Option<u64> {
        let Some(who) = who else { return Some(0) };
        self.with(|shelf| {
            let most = limit::most(shelf)?;
            let mut day = lock(&self.day);
            if day.is_none() {
                *day = Some(Day::last(shelf)?);
            }
            Ok(day.as_mut().and_then(|d| d.take(answers::now(), who, n, most)))
        })
        .inspect_err(|e| eprintln!("ferry: {e}"))
        .ok()
        .flatten()
    }
    /// Writes down what was sent. They never got the last `left` bytes of it.
    pub(super) fn sent(&self, day: u64, who: Option<IpAddr>, requested: u64, left: u64) {
        let Some(who) = who else { return };
        if let Some(all) = lock(&self.day).as_mut()
            && let Err(e) = all.finish(&lock(&self.first), day, who, requested, left)
        {
            eprintln!("ferry: {e}");
        }
    }
}
