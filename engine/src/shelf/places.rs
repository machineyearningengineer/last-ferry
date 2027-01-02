//! Where each of your devices is. Your place in a chapter is wherever you read last, on any of them. If another one was
//! somewhere else in it, you hear about that once, because you may have wanted that one.
use super::{
    Shelf,
    rows::{FOUND, Found, Series, Work},
    yours::{At, Fact},
};
use crate::R;
use ferry_core::{Place, Print};
use rusqlite::params;
use std::collections::BTreeMap;

/// A comic page is a whole file. The compact form is also what older devices read.
fn picture(file: u64) -> Option<String> {
    Place { file, page: None, seconds: None, part: None, characters: None, words: None }.write()
}

/// An unsigned local archive can exceed the release limit. Keep its old page number.
pub(super) fn progress(file: u64) -> String {
    picture(file).unwrap_or_else(|| file.to_string())
}

impl Work {
    /// A fragment alone never includes the address that gives access to the owner's shelf.
    pub(crate) fn destination(&self, page: Option<u32>) -> (Option<String>, Option<String>) {
        let place = page.map(u64::from).filter(|&n| n <= self.pages && self.cover.is_some()).and_then(picture);
        let fragment = self.release.zip(place.as_ref()).map(|(release, raw)| format!("#/{release}/{raw}"));
        (place, fragment)
    }
}

/// Somebody who has what isn't here.
pub(crate) struct Keeper {
    pub(crate) name: String,
    /// It's one of your own devices.
    pub(crate) yours: bool,
    pub(crate) works: u64,
    /// When they last said so, in seconds since 1970.
    pub(crate) heard: Option<u64>,
}
/// Another place in the same chapter.
pub(crate) struct Elsewhere {
    pub(crate) name: String,
    pub(crate) page: u32,
    /// It was this device, before you read on with another one.
    pub(crate) here: bool,
}
impl Shelf {
    /// The page you stopped on. Never ask for a download just to draw the shelf.
    pub(crate) fn preview(&self, work: &Work) -> R<Option<Print>> {
        let Some(offset) = work.at.page.and_then(|n| n.checked_sub(1)).filter(|_| work.here()) else {
            return Ok(None);
        };
        let sql = format!(
            "select {FOUND} from file join page on page.file = file.id where file.work = ? order by file.spot, file.id, page.spot limit 1 offset ?"
        );
        let page = self.db.one(&sql, params![work.id, offset], |r| Found::read(r, 0))?;
        Ok(page.filter(|p| p.opens() && p.packed > 0).map(|p| p.print))
    }
    /// A new link must resolve exactly. The comic reader indexes one picture per entry.
    pub(crate) fn position(&self, work: &Work, page: Option<u64>, place: Option<&str>) -> R<Option<u64>> {
        let Some(raw) = place else { return Ok(page) };
        if page.is_some() {
            return Err("Give either a page or a place".into());
        }
        let place = Place::read(raw).ok_or("That isn't a place in a release")?;
        let list = self.signed(work.id)?.ok_or("There's no list of files for this chapter")?;
        let file = place.target(&list.files).and_then(|run| run.first()).ok_or("There's no such place")?;
        if file.kind.picture().is_none() || list.files.iter().any(|f| f.whole.is_some()) {
            return Err("This reader can only open places in comics".into());
        }
        Ok(Some(place.file))
    }
    /// Finishes this chapter and every one before it that you hadn't, and says which, as they were. The last one is this one, so
    /// what comes next is the chapter after it.
    pub(crate) fn read_up_to(&self, work: Work) -> R<Vec<Work>> {
        let change = self.begin_for(&work)?;
        let sql = "select place from series where id = (select part from work where id = ?)";
        let series: Vec<u8> = self.db.one(sql, [work.id], |r| r.get(0))?.ok_or("It isn't in a series")?;
        let sql = "select id from chapter where part = (select part from work where id = ?1)
            and spot <= (select spot from chapter where id = ?2) order by spot";
        let ids = self.db.all(sql, params![work.id, work.chapter], |r| r.get(0))?;
        let mut all: Vec<Work> = self.chapters(&series, ids)?.into_iter().filter(|c| !c.done).map(|c| c.work).collect();
        // The edition you pointed at is the one you read.
        if let Some(last) = all.last_mut().filter(|last| last.chapter == work.chapter) {
            *last = work;
        }
        self.finished(&all)?;
        change.finish()?;
        Ok(all)
    }
    /// What `read_to` does, for a work that was checked inside this change.
    pub(crate) fn reads(&self, work: &Work, page: u32, skipped: bool) -> R<At> {
        let pages = u32::try_from(work.pages).unwrap_or(u32::MAX);
        let page = page.clamp(1, pages.max(1));
        let done = page >= pages && !skipped;
        let all = [("place", progress(page.into())), ("done", "1".into())];
        self.does(work, all.into_iter().take(if done { 2 } else { 1 }))
    }
    /// Finishes whatever this picks. Nothing else changes between the two.
    pub(crate) fn finish(&self, pick: impl FnOnce() -> R<Vec<Work>>) -> R<()> {
        let change = self.begin()?;
        self.finished(&pick()?)?;
        change.finish()
    }
    fn finished(&self, all: &[Work]) -> R<()> {
        for one in all {
            self.does(one, [("place", progress(one.pages.max(1))), ("done", "1".into())].into_iter())?;
        }
        Ok(())
    }
    /// Says this device is on this page. One fact for each device, however much you read. Whatever the others were doing,
    /// you've seen it by now.
    pub(super) fn now_at(&self, same: &[u8], page: u32) -> R<()> {
        let Some(me) = self.own("me")? else { return Ok(()) };
        let at = self.reading_tick(me.as_bytes(), "now", 0)?;
        let value = format!("{} {page}", crate::answers::hex(same));
        self.keep(&Fact { about: me.clone().into(), what: "now".into(), spot: 0, value, at })?;
        let sql = "insert or replace into own select 'met ' || cast(about as text), at from yours.fact where what = 'now' and about <> ?";
        self.db.run(sql, [me.as_bytes()]).map(drop)
    }
    /// Where your devices were in this work, if that isn't where you are. Nothing, once you've read on from there.
    pub(crate) fn elsewhere(&self, work: &Work) -> R<Vec<Elsewhere>> {
        let (Some(me), Some(page), false) = (self.own("me")?, work.at.page, work.at.done) else { return Ok(vec![]) };
        let sql = "select n.value, cast(substr(f.value, 66) as integer), f.about = ?2 from yours.fact f
            join yours.fact n on n.about = f.about and n.what = 'name' and n.value <> ''
            left join own on own.name = 'met ' || cast(f.about as text)
            where f.what = 'now' and substr(f.value, 1, 64) = (select lower(hex(same)) from work where id = ?1)
            and cast(substr(f.value, 66) as integer) between 1 and ?3 and cast(substr(f.value, 66) as integer) <> ?4
            and (f.about = ?2 or f.at > coalesce(own.value, 0)) order by f.at desc";
        self.db.all(sql, params![work.id, me.as_bytes(), work.pages as i64, page], |r| {
            Ok(Elsewhere { name: r.get(0)?, page: r.get(1)?, here: r.get(2)? })
        })
    }
    /// Writes down who we heard from, what they're called and when. It's as much as anybody can say about what they have.
    pub(crate) fn heard_from(&self, key: &str, name: &str, now: u64) -> R<()> {
        self.set(&format!("heard {key}"), &format!("{now} {name}"))
    }
    /// Who has the chapters of a series that aren't here.
    pub(crate) fn keepers(&self, series: &Series) -> R<Vec<Keeper>> {
        let sql = "select source from work where part = ? and away > 0 and source <> ''";
        let mut by: BTreeMap<String, u64> = BTreeMap::new();
        self.db.all(sql, [series.id], |r| r.get(0))?.into_iter().for_each(|key| *by.entry(key).or_default() += 1);
        let one = |(key, works): (String, u64)| {
            let said = self.own(&format!("heard {key}"))?.unwrap_or_default();
            let (at, name) = said.split_once(' ').unwrap_or_default();
            let device = self.device(|link| link.rsplit_once('#').is_some_and(|(_, its)| its == key))?;
            Ok(Keeper {
                yours: device.is_some(),
                name: device.unwrap_or_else(|| name.into()),
                works,
                heard: at.parse().ok(),
            })
        };
        let mut all = by.into_iter().map(one).collect::<R<Vec<_>>>()?;
        all.sort_by_key(|one| std::cmp::Reverse(one.works));
        Ok(all)
    }
    /// What the device at this link is called, if it's one of yours.
    pub(crate) fn device_at(&self, link: &str) -> R<Option<String>> {
        self.device(|its| its == link)
    }
    /// From the names, because there are only as many of those as devices.
    pub(super) fn device(&self, is: impl Fn(&str) -> bool) -> R<Option<String>> {
        let sql = "select f.value, n.value from yours.fact n cross join yours.fact f on f.about = n.about and f.what = 'ferry'
            where n.what = 'name' and n.value <> ''";
        let all = self.db.all(sql, [], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))?;
        Ok(all.into_iter().find(|(link, _)| is(link)).map(|(_, name)| name))
    }
}

#[cfg(test)]
mod tests;
