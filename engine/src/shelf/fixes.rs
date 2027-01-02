//! A chapter its publisher fixed. The newest version opens, and where you were comes along, so nobody reads a mistake that
//! was put right. The older ones stay beside it until you remove them.
//!
//! Only the same key's releases are versions of each other. Somebody else's is another edition, whatever it says.
//! research/proofs/Carry.tla checks that what you took back stays taken back.
use super::{
    Shelf,
    again::parse,
    rows::{Sealed, Series, WORK, Work},
    yours::Fact,
};
use crate::{
    R,
    answers::{hex, unhex},
};
use ferry_core::{Print, format::Release, verdict::line};
use rusqlite::params;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
};

/// What's known about one version.
#[derive(Clone, Default)]
pub(crate) struct Fix {
    /// The work that opens instead of this one.
    pub(super) opens: Option<i64>,
    /// The newest version, if this isn't it. It may not be here yet.
    pub(crate) newer: Option<Print>,
    /// Which version this is. 0, if nobody had to look.
    pub(crate) number: u64,
    /// What was fixed, in the publisher's words.
    pub(crate) note: Option<String>,
    /// The pages that were fixed since you read them.
    pub(crate) pages: Vec<u32>,
    /// Whose version somebody changed to make this one, in words.
    pub(crate) changed: Option<String>,
}
struct Version {
    work: i64,
    same: Vec<u8>,
    here: bool,
    seen: Option<i64>,
    print: Print,
    list: Release,
}
impl Version {
    fn turn(&self) -> (u64, Print) {
        line(&self.list, self.print).1
    }
    fn pages(&self) -> Vec<Print> {
        self.list.files.iter().map(|f| f.print).collect()
    }
}
/// Every version of one thing, the oldest first. There are always at least two.
struct Versions(Vec<Version>);
impl Versions {
    /// The newest one, and the one to open. A whole chapter isn't swapped for one that can't be opened yet.
    fn best(&self) -> Option<(&Version, &Version)> {
        let newest = self.0.last()?;
        Some((newest, self.0.iter().rev().find(|v| v.here).unwrap_or(newest)))
    }
}

/// Where each page went. A page that's still there is found by its print, and one that was changed by what's around it.
/// No two pages go to the same place, and one that was taken out goes nowhere.
fn moved(old: &[Print], new: &[Print]) -> Vec<Option<usize>> {
    let mut at: HashMap<Print, Vec<usize>> = HashMap::new();
    for (n, print) in new.iter().enumerate() {
        at.entry(*print).or_default().push(n);
    }
    let mut used = HashSet::new();
    let mut out: Vec<Option<usize>> =
        old.iter().enumerate().map(|(n, p)| (new.get(n) == Some(p) && used.insert(n)).then_some(n)).collect();
    for (n, print) in old.iter().enumerate().filter(|(n, _)| out.get(*n) == Some(&None)).collect::<Vec<_>>() {
        let free = at.get(print).into_iter().flatten().filter(|to| !used.contains(*to));
        let to = free.min_by_key(|to| to.abs_diff(n)).copied();
        used.extend(to);
        out[n] = to;
    }
    for n in 0..out.len() {
        if out[n].is_none() {
            let next = n.checked_sub(1).and_then(|before| out[before]).map(|to| to + 1);
            let to = [next, Some(n)].into_iter().flatten().find(|to| *to < new.len() && !used.contains(to));
            used.extend(to);
            out[n] = to;
        }
    }
    out
}
/// Pages are counted from 1.
fn to_page(moved: &[Option<usize>], page: i64) -> Option<i64> {
    let to = (*moved.get(usize::try_from(page).ok()?.checked_sub(1)?)?)?;
    i64::try_from(to + 1).ok()
}
fn numbers(text: &str) -> impl Iterator<Item = i64> {
    text.split(' ').filter_map(|n| n.parse().ok())
}

impl Shelf {
    /// Every work in a chapter, in reading order.
    fn every(&self, chapter: i64) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where chapter = ? order by spot"), [chapter], Work::read)
    }
    /// What was signed for a work. It was checked before it was written down.
    pub(super) fn signed(&self, work: i64) -> R<Option<Release>> {
        let raw = self.list_bytes("select release from work where id = ?", [work])?;
        Ok(raw.and_then(|raw| parse(&raw)))
    }
    fn versions(&self, all: &[Work]) -> R<Vec<Versions>> {
        let mut by: BTreeMap<&str, Vec<&Work>> = BTreeMap::new();
        for w in all {
            by.entry(w.by.as_deref().unwrap_or("")).or_default().push(w);
        }
        let mut lines: BTreeMap<_, Vec<Version>> = BTreeMap::new();
        for w in by.into_iter().filter(|(by, all)| !by.is_empty() && all.len() > 1).flat_map(|(_, all)| all) {
            if let (Some(print), Some(same), Some(list)) = (w.release, w.same.clone(), self.signed(w.id)?) {
                let one = Version { work: w.id, same, here: w.here(), seen: w.seen, print, list };
                lines.entry(line(&one.list, print).0).or_default().push(one);
            }
        }
        let mut all: Vec<_> = lines.into_values().filter(|all| all.len() > 1).map(Versions).collect();
        all.iter_mut().for_each(|all| all.0.sort_by_key(Version::turn));
        Ok(all)
    }
    /// Every work in a chapter, and what's known about each. `about` is one somebody has open.
    pub(super) fn known_in(&self, chapter: i64, about: Option<i64>) -> R<Vec<Work>> {
        let mut all = self.every(chapter)?;
        for line in self.versions(&all)? {
            let Some((newest, opens)) = line.best() else { continue };
            for v in &line.0 {
                if let Some(w) = all.iter_mut().find(|w| w.id == v.work) {
                    w.fix.opens = (v.turn() != opens.turn()).then_some(opens.work);
                    w.fix.newer = (v.turn() != newest.turn()).then_some(newest.print);
                    (w.fix.number, w.fix.note) = (v.list.number, v.list.note.clone());
                }
            }
        }
        for w in &mut all {
            w.fix.changed = self.changed(w)?;
            if let (None, Some(page), Some(same)) = (w.fix.opens, w.at.page, &w.same) {
                let fixed = self.fixed(same)?.unwrap_or_default();
                // Whoever is halfway will see the rest anyway.
                let read = numbers(&fixed).filter_map(|n| u32::try_from(n).ok()).filter(|n| w.at.done || *n < page);
                w.fix.pages = read.collect();
            }
            if w.fix.number == 0
                && (about == Some(w.id) || !w.fix.pages.is_empty())
                && let Some(list) = self.signed(w.id)?
            {
                (w.fix.number, w.fix.note) = (list.number, list.note);
            }
        }
        Ok(all)
    }
    /// The version to open instead of this one, or itself.
    pub(crate) fn latest(&self, work: Work) -> R<Work> {
        let mut all = self.known_in(work.chapter.unwrap_or(-1), None)?;
        let to = all.iter().find(|w| w.id == work.id).and_then(|w| w.fix.opens);
        let to = to.and_then(|to| all.iter().position(|w| w.id == to));
        Ok(to.map_or(work, |to| all.swap_remove(to)))
    }
    /// A series looks like the version of its first chapter that opens.
    pub(super) fn front(&self, mut series: Series) -> R<Series> {
        if series.works > series.chapters
            && let Some(first) = self.first_in(series.id)?
        {
            let first = self.latest(first)?;
            series.first = first.release;
            if !series.picked {
                series.cover = first.cover.or(series.cover);
            }
        }
        Ok(series)
    }

    /// Which pages to say were fixed, if you haven't opened it since.
    fn fixed(&self, same: &[u8]) -> R<Option<String>> {
        let sql = "select f.value from yours.fact f join yours.fact p using (about, spot, at)
            where f.about = ? and f.spot = 0 and f.what = 'fixed' and f.value <> '' and p.what = 'place' and p.value <> ''";
        self.db.one(sql, [same], |r| r.get(0))
    }
    /// Brings where you were along, in every chapter of a series that has more than one version of something.
    pub(super) fn bring(&self, series: i64) -> R<()> {
        let sql = "select chapter, \"by\" from work where part = ? order by spot";
        let read = |r: &rusqlite::Row| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<String>>(1)?));
        let (mut seen, mut twice) = (HashSet::new(), BTreeSet::new());
        for (chapter, by) in self.db.all(sql, [series], read)? {
            if let (Some(chapter), Some(by)) = (chapter, by)
                && !seen.insert((chapter, by))
            {
                twice.insert(chapter);
            }
        }
        twice.into_iter().try_for_each(|chapter| self.bring_in(chapter))
    }
    /// The same, for one chapter. It only ever goes from an older version to a newer one.
    pub(super) fn bring_in(&self, chapter: i64) -> R<()> {
        for line in self.versions(&self.every(chapter)?)? {
            let Some((newest, opens)) = line.best() else { continue };
            let mut old: Vec<&Version> = line.0.iter().collect();
            // The last thing you did has the last word. If it was brought along before, the later version knows more of it.
            old.sort_by_key(|v| (v.seen, Reverse(v.turn())));
            let both = [Some(newest), (opens.turn() != newest.turn()).then_some(opens)];
            for to in both.into_iter().flatten() {
                for from in old.iter().filter(|from| from.turn() < to.turn()) {
                    self.carry((&from.same, &from.pages()), (&to.same, &to.pages()), true)?;
                }
            }
        }
        Ok(())
    }
    /// Everything you did in one version, done in another one at the very same time. So doing this twice changes nothing, all
    /// your devices end up with the same, and whatever you did later still counts. `tell` says which pages are new to you.
    pub(super) fn carry(&self, from: (&[u8], &[Print]), to: (&[u8], &[Print]), tell: bool) -> R<()> {
        let sql = "select what, spot, value, at from yours.fact where about = ? and what in ('place', 'done', 'mark', 'star', 'when', 'way', 'maker', 'rating', 'tag', 'nickname', 'retitle', 'renumber', 'byline', 'synopsis', 'jacket')";
        let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
        let did: Vec<(String, i64, String, i64)> = self.db.all(sql, [from.0], read)?;
        // Another length, and not one page the same: that's another book with the same name.
        let kin = from.1.len() == to.1.len() || from.1.iter().any(|print| to.1.contains(print));
        if from.0 == to.0 || !kin {
            return Ok(());
        }
        self.follows(from.0, to.0)?;
        let map = moved(from.1, to.1);
        self.carry_jots(from.0, to.0, |page| to_page(&map, page))?;
        if did.is_empty() {
            return Ok(());
        }
        let (first, last) = (from.1.len() as i64, to.1.len() as i64);
        let done = did.iter().any(|(what, _, value, _)| what == "done" && !value.is_empty());
        let place = did.iter().find(|(what, _, value, _)| what == "place" && !value.is_empty());
        if let Some((.., at)) = place.filter(|_| tell)
            && self.news_to_you(to.0, *at)?
        {
            let had: HashSet<&Print> = from.1.iter().collect();
            let new = (1..).zip(to.1).filter(|(_, print)| !had.contains(print)).map(|(n, _)| n);
            let before = self.fixed(from.0)?.unwrap_or_default();
            let all: BTreeSet<i64> = new.chain(numbers(&before).filter_map(|n| to_page(&map, n))).collect();
            let mut value = String::new();
            for n in all.iter().map(i64::to_string) {
                if value.len() + n.len() < 500 {
                    value += if value.is_empty() { "" } else { " " };
                    value += &n;
                }
            }
            if !value.is_empty() {
                self.keep(&Fact { about: to.0.into(), what: "fixed".into(), spot: 0, value, at: *at })?;
            }
        }
        for (what, mut spot, mut value, at) in did {
            if what == "mark" {
                let Some(to) = to_page(&map, spot) else { continue }; // that page is only in the old one
                spot = to;
            }
            if let Some(page) = (what == "place").then(|| value.parse::<i64>().ok()).flatten() {
                let end = done && page >= first;
                let page = if end { last } else { to_page(&map, page).unwrap_or(page.clamp(1, last.max(1))) };
                value = super::places::progress(u64::try_from(page)?);
            }
            self.keep(&Fact { about: to.0.into(), what, spot, value, at })?;
        }
        self.remember(to.0)
    }
    /// Whether to say what was fixed. Not if you opened the new one yourself, and only went back to the old one since.
    fn news_to_you(&self, same: &[u8], at: i64) -> R<bool> {
        let sql = "select at from yours.fact where about = ? and what = 'place' and spot = 0 and value <> ''";
        let Some(seen) = self.db.one(sql, [same], |r| r.get::<_, i64>(0))? else { return Ok(true) };
        Ok(seen < at && self.fixed(same)?.is_some())
    }
    /// Where to show a mark: in the version that opens, on the page it's on there. Nothing, if you took it off there.
    pub(super) fn marked(&self, work: Work, page: u32, at: i64) -> R<Option<(Work, u32)>> {
        let mut all = self.every(work.chapter.unwrap_or(-1))?;
        for line in self.versions(&all)? {
            let (Some(from), Some((_, opens))) = (line.0.iter().find(|v| v.work == work.id), line.best()) else {
                continue;
            };
            if from.same == opens.same {
                break;
            }
            let sql = "select spot from yours.fact where about = ? and what = ? and at = ? and value <> '' limit 1";
            let what = if page == 0 { super::yours::marks::STAR } else { "mark" };
            let there = self.db.one(sql, params![opens.same, what, at], |r| r.get::<_, u32>(0))?;
            let goes = page == 0 || to_page(&moved(&from.pages(), &opens.pages()), page.into()).is_some();
            let to = all.iter().position(|w| w.id == opens.work);
            return Ok(match (there, to) {
                (Some(page), Some(to)) => Some((all.swap_remove(to), page)),
                // It was made in a newer one, or its page was taken out. So it's still where it was.
                _ if from.turn() > opens.turn() || !goes => Some((work, page)),
                _ => None,
            });
        }
        Ok(Some((work, page)))
    }

    /// Where a file that's in no folder belongs. It's a series of its own, and a fix of it is in the same one.
    pub(super) fn lone(&self, sealed: &Sealed, place: &[u8]) -> R<Vec<u8>> {
        let ((by, first), _) = line(&sealed.list, Print::of(&sealed.raw));
        let name = format!("lone {by} {first}");
        let known = match self.own(&name)?.and_then(|at| unhex(&at)) {
            Some(at) => Some(at),
            None => self.work_of(&first)?.map(|w| self.series_of(w.id)).transpose()?.flatten().map(|s| s.place),
        };
        let sql = "select 1 from work where part = (select id from series where place = ?) and \"by\" = ? limit 1";
        if let Some(at) = known.filter(|at| !at.ends_with(b"/"))
            && self.db.one(sql, params![at, by.to_string()], |_| Ok(()))?.is_some()
        {
            return Ok(at);
        }
        self.set(&name, &hex(place))?;
        Ok(place.to_vec())
    }
}

#[cfg(test)]
pub(super) mod tests;
mod together;
