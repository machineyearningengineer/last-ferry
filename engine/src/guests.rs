//! Who's being sent something right now, so a program can show it.
use crate::{R, answers, shelf::Shelf};
use ferry_core::Print;
use std::{
    collections::HashMap,
    net::IpAddr,
    time::{Duration, Instant},
};

/// How long after the last page we still say we're sending to somebody.
const LINGER: Duration = Duration::from_secs(5);
/// Who had a page from us lately, and which one.
#[derive(Default)]
pub(crate) struct Guests {
    last: HashMap<IpAddr, (Instant, Print)>,
    told: Option<Instant>,
}
impl Guests {
    /// Remembers it. About once a second it also says who to write down, so the index isn't written for every page.
    pub(crate) fn gave(&mut self, who: IpAddr, page: Print) -> Option<Vec<Print>> {
        let now = Instant::now();
        self.last.insert(who, (now, page));
        if self.told.is_some_and(|at| now - at < Duration::from_secs(1)) {
            return None;
        }
        self.told = Some(now);
        self.last.retain(|_, (at, _)| now - *at < LINGER);
        Some(self.last.values().map(|(_, page)| *page).collect())
    }
}
/// Who we're sending to, and which works. Any program with this shelf open can ask, and it goes stale by itself.
pub(crate) fn sending(shelf: &Shelf) -> R<(usize, Vec<i64>)> {
    let Some(said) = shelf.own("sending")? else { return Ok((0, vec![])) };
    let (at, people, works): (u64, usize, Vec<i64>) = serde_json::from_str(&said)?;
    Ok(if answers::now().saturating_sub(at) > LINGER.as_secs() { (0, vec![]) } else { (people, works) })
}
pub(crate) fn write_down(shelf: &Shelf, pages: &[Print]) -> R<()> {
    let mut works = vec![];
    for page in pages {
        works.extend(shelf.work_with(page)?);
    }
    works.sort_unstable();
    works.dedup();
    shelf.set("sending", &serde_json::to_string(&(answers::now(), pages.len(), works))?)
}
