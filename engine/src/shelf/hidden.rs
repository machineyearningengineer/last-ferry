//! What you keep private. Your own devices see it. Nobody else does, invited or not.
//!
//! Each series you choose gets a number, made from where its folder is, and one line says whether that choice still holds.
//! The series' name and its chapters point at the number, so another device finds it whatever the folder is called there.
//! Whatever points at a choice that holds is private, unless you shared that very series later. Sharing one never opens
//! another that you chose, so when it isn't clear which one you meant, it stays private.
use super::{
    Fact, Shelf,
    rows::{SERIES, Series},
};
use crate::{R, find::plain};
use ferry_core::Print;
use rusqlite::{Row, params};
use std::collections::BTreeMap;

mod server;
#[cfg(test)]
pub(super) mod tests;

const WHAT: &str = "private";
/// What the line that says whether a choice holds is about. Its `spot` is the choice's number.
const CHOICE: &[u8] = b"private";
/// It holds.
const HOLDS: &str = "1";
/// How a chapter points at a choice, and how a name does.
const CHAPTER: &str = "chapter";
/// Where a choice came from, if Ferry made it for you because the comics came from a server. Same `about` and `spot`.
const SERVER: &str = "server";
const NAME: &str = "name";

/// One choice, as a series here sees it.
#[derive(Clone, Copy)]
struct Choice {
    id: i64,
    holds: bool,
    at: i64,
    /// How many of the series' chapters point at it, and whether its name does.
    has: i64,
    named: bool,
    /// Ferry made it, for something from a server, and you've said nothing about it since.
    mild: bool,
}
/// What a series is known by here.
struct Known<'a> {
    id: i64,
    place: &'a [u8],
    title: &'a str,
}
impl<'a> Known<'a> {
    fn of(series: &'a Series) -> Known<'a> {
        Known { id: series.id, place: &series.place, title: &series.title }
    }
    /// What its name is known by. Nothing, if it has none.
    fn name(&self) -> Option<Vec<u8>> {
        let title = plain(self.title);
        (!title.is_empty()).then(|| hash(&[b"private name ", title.as_bytes()]))
    }
}
fn hash(parts: &[&[u8]]) -> Vec<u8> {
    Print::of(&parts.concat()).as_bytes().to_vec()
}

impl Shelf {
    /// What a folder is known by. The number of a choice made for it comes from the same.
    fn folder_of(&self, place: &[u8]) -> (Vec<u8>, i64) {
        let about = hash(&[b"private in ", self.called.as_bytes(), b"/", place]);
        // A number that JSON can carry, and never 0.
        let id = super::entries::short_number(&about);
        (about, id)
    }
    fn says(&self, about: &[u8], spot: i64, value: &str, at: i64) -> R<bool> {
        self.keep(&Fact { about: about.into(), what: WHAT.into(), spot, value: value.into(), at })
    }
    fn said(&self, about: &[u8], spot: i64) -> R<Option<(String, i64)>> {
        let sql = "select value, at from yours.fact where about = ? and what = 'private' and spot = ?";
        self.db.one(sql, params![about, spot], |r| Ok((r.get(0)?, r.get(1)?)))
    }
    /// The choice a folder goes by here.
    fn goes_by(&self, place: &[u8]) -> R<Option<i64>> {
        Ok(self.said(&self.folder_of(place).0, 0)?.and_then(|(id, _)| id.parse().ok()))
    }
    /// Every choice that a series' name or chapters point at.
    fn choices(&self, series: &Known) -> R<Vec<Choice>> {
        let holds = "cross join yours.fact c on c.about = ?1 and c.what = 'private' and c.spot = p.spot
            left join yours.fact s on s.about = ?1 and s.what = 'server' and s.spot = p.spot";
        let says = "select c.spot, c.value, c.at, coalesce(s.at >= c.at, 0) from";
        let name = format!("{says} yours.fact p {holds} where p.about = ?2 and p.what = 'private'");
        let chapters = format!(
            "{says} work cross join yours.fact p on p.about = same and p.what = 'private' {holds} where part = ?2"
        );
        let read = |r: &Row| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?));
        let named = series.name().map_or(Ok(vec![]), |title| self.db.all(&name, params![CHOICE, title], read))?;
        let has = self.db.all(&chapters, params![CHOICE, series.id], read)?;
        let mut all = BTreeMap::new();
        for ((id, value, at, mild), named) in
            named.into_iter().map(|c| (c, true)).chain(has.into_iter().map(|c| (c, false)))
        {
            let one = all.entry(id).or_insert(Choice { id, holds: value == HOLDS, at, has: 0, named, mild });
            one.has += i64::from(!named);
        }
        Ok(all.into_values().collect())
    }
    /// Keeps a series private, or shares it again.
    pub(crate) fn keep_private(&self, series: &Series, yes: bool) -> R<()> {
        let change = self.begin()?;
        self.choose_private(series, yes)?;
        change.commit()
    }
    pub(crate) fn choose_private(&self, series: &Series, yes: bool) -> R<()> {
        let (at, series, (about, id)) = (self.tick()?, Known::of(series), self.folder_of(&series.place));
        // It still came from a server, and its next comic belongs with it.
        if let Some((value, at)) = self.goes_by(series.place)?.map_or(Ok(None), |id| self.server_in(id))? {
            self.keep(&Fact { about: CHOICE.into(), what: SERVER.into(), spot: id, value, at })?;
        }
        if yes {
            series.name().map(|name| self.says(&name, id, NAME, at)).transpose()?;
            self.point(series.id, id, at)?;
        } else {
            for one in self.choices(&series)?.into_iter().filter(|one| one.holds) {
                if self.same_series(&series, &one)? {
                    self.says(CHOICE, one.id, "", at)?;
                }
            }
        }
        self.says(CHOICE, id, if yes { HOLDS } else { "" }, at)?;
        self.says(&about, 0, &id.to_string(), at)?;
        Ok(())
    }
    /// Keeps a folder private before anything from a server is put in it, and remembers which server. If you chose that
    /// for it yourself, there's nothing to add.
    pub(crate) fn keep_from(&self, place: &[u8], server: &str) -> R<()> {
        let change = self.begin()?;
        let by = self.goes_by(place)?.map_or(Ok(None), |id| self.said(CHOICE, id))?;
        if by.is_some_and(|(value, _)| value == HOLDS) {
            return Ok(());
        }
        let (at, (about, id)) = (self.tick()?, self.folder_of(place));
        self.keep(&Fact { about: CHOICE.into(), what: SERVER.into(), spot: id, value: server.into(), at })?;
        self.says(CHOICE, id, HOLDS, at)?;
        self.says(&about, 0, &id.to_string(), at)?;
        change.commit()
    }
    /// The server a folder's comics came from, whether or not you've shared it since, moved it or gave it another name.
    pub(crate) fn server_of(&self, place: &[u8]) -> R<Option<String>> {
        let id = self.goes_by(place)?.unwrap_or(self.folder_of(place).1);
        Ok(self.server_in(id)?.map(|(server, _)| server))
    }
    fn server_in(&self, id: i64) -> R<Option<(String, i64)>> {
        let sql = "select value, at from yours.fact where about = ? and what = ? and spot = ?";
        self.db.one(sql, params![CHOICE, SERVER, id], |r| Ok((r.get(0)?, r.get(1)?)))
    }
    /// The folder for a comic with these pages, if it came from a server, here or on another device, and you haven't shared
    /// it there.
    pub(crate) fn apart(&self, pages: &Print, series: &str) -> R<Option<String>> {
        let place = self.still_from(pages)?.map(|from| self.place_from(&from, series)).transpose()?;
        Ok(place.map(|place| String::from_utf8_lossy(&place).trim_end_matches('/').to_string()))
    }
    fn still_from(&self, pages: &Print) -> R<Option<String>> {
        let sql = "select s.value from yours.fact p
            cross join yours.fact c on c.about = ?1 and c.what = 'private' and c.spot = p.spot and c.value = ?3
            cross join yours.fact s on s.about = ?1 and s.what = 'server' and s.spot = p.spot
            where p.about = ?2 and p.what = 'private' limit 1";
        self.db.one(sql, params![CHOICE, pages.as_bytes(), HOLDS], |r| r.get(0))
    }
    /// The folder for a series from a server: one that's private, or that came from there. If you share something else by
    /// that name, this gets the server's name beside its own.
    pub(crate) fn place_from(&self, server: &str, series: &str) -> R<Vec<u8>> {
        let (id, called) = server.split_once(' ').unwrap_or((server, server));
        let label = |n: u32| match n {
            0 => series.to_string(),
            1 => format!("{series} ({called})"),
            _ => format!("{series} ({called} {n})"),
        };
        for name in (0..1000).map(label) {
            let mut fine = true;
            for (place, private) in self.folders_called(&name)? {
                let from = self.server_of(&place)?;
                let ours = private || from.is_some_and(|from| from.split(' ').next() == Some(id));
                if ours && place.ends_with(b"/") {
                    return Ok(place);
                }
                fine &= ours;
            }
            if fine {
                return Ok(format!("{name}/").into_bytes());
            }
        }
        Err("Too many folders have that name".into())
    }
    /// The folder of every series with this name, and whether it's private. A folder counts by its own name too, because
    /// its comics can say that the series is called something else.
    fn folders_called(&self, name: &str) -> R<Vec<(Vec<u8>, bool)>> {
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, String>(1)?, r.get(2)?));
        let all = self.db.all("select place, title, private from series", [], read)?;
        let (name, folder) = (plain(name), |place: &[u8]| {
            let place = String::from_utf8_lossy(place);
            place.strip_suffix('/').map(|place| plain(place.rsplit('/').next().unwrap_or_default()))
        });
        Ok(all
            .into_iter()
            .filter(|(place, title, _)| plain(title) == name || folder(place).as_ref() == Some(&name))
            .map(|(place, _, hidden)| (place, hidden))
            .collect())
    }
    /// Whether a choice was made for this very series, here or on another device. Having the same chapters isn't enough,
    /// because a collection of the best ones has them too.
    fn same_series(&self, series: &Known, one: &Choice) -> R<bool> {
        if self.folder_of(series.place).1 == one.id {
            return Ok(true);
        }
        let sql = "select place from series where private = 1 and id <> ?";
        let others = self.db.all(sql, [series.id], |r| r.get::<_, Vec<u8>>(0))?;
        let theirs = others.iter().map(|other| self.goes_by(other)).collect::<R<Vec<_>>>()?;
        Ok(one.named && !theirs.contains(&Some(one.id)))
    }
    /// Points every chapter of a series at a choice.
    fn point(&self, series: i64, id: i64, at: i64) -> R<()> {
        let sql = "insert or ignore into yours.fact(about, what, spot, value, at)
            select same, 'private', ?, ?, ? from work where part = ? and same is not null";
        if self.db.run(sql, params![id, CHAPTER, at, series])? > 0 { self.private_told() } else { Ok(()) }
    }
    pub(crate) fn is_private(&self, series: &Series) -> R<bool> {
        let sql = "select private from series where id = ?";
        Ok(self.db.one(sql, [series.id], |r| r.get(0))?.unwrap_or(true))
    }
    /// What a series is known by to whoever asks about it.
    pub(crate) fn place_of(&self, part: i64) -> R<Option<Vec<u8>>> {
        self.db.one("select place from series where id = ?", [part], |r| r.get(0))
    }
    /// Every series that's private here, in no order.
    pub(crate) fn private(&self) -> R<Vec<Series>> {
        self.db.all(&format!("{SERIES} where private = 1"), [], Series::read)
    }
    /// Counts each change to what you keep private, in this folder or another one.
    pub(super) fn private_told(&self) -> R<()> {
        let sql = "insert into yours.choice(shelf, name, value) values('', 'private', 1) on conflict do update set value = value + 1";
        self.db.run(sql, []).map(drop)
    }
    fn private_mark(&self) -> R<String> {
        let sql = "select value from yours.choice where shelf = '' and name = 'private'";
        Ok(self.db.one(sql, [], |r| r.get(0))?.unwrap_or_default())
    }
    /// Whether anybody has looked at all of this folder yet.
    pub(crate) fn looked(&self) -> R<bool> {
        Ok(self.own("known")?.is_some())
    }
    /// From here on, whatever is private stays private, even once it's signed. Something new is private too, and a chapter
    /// that wasn't read yet may say that you chose it.
    pub(crate) fn hold(&self) -> R<()> {
        if self.held()? { Ok(()) } else { self.set("held", "1") }
    }
    pub(crate) fn held(&self) -> R<bool> {
        Ok(self.own("held")?.is_some())
    }
    /// Every work's pages are known, so it's over if all of the folder was looked at too.
    pub(crate) fn let_go(&self) -> R<()> {
        if self.held()? && self.looked()? { self.unset("held") } else { Ok(()) }
    }
    /// Works out again which series are private, wherever something changed. A new one is private until this has seen it.
    pub(crate) fn veil(&self) -> R<()> {
        let held = self.held()?;
        loop {
            let mark = self.private_mark()?;
            let which = if self.own("veil")?.as_ref() == Some(&mark) { "where checked = 0" } else { "" };
            let sql = format!("select id, place, title, private, checked from series {which}");
            let read = |r: &Row| {
                Ok((r.get(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get::<_, bool>(4)?))
            };
            for (id, place, title, was, checked) in self.db.all(&sql, [], read)? {
                if held && was {
                    if checked {
                        self.db.run("update series set checked = 0 where id = ?", [id])?;
                    }
                    continue;
                }
                if !checked {
                    self.meet(id)?;
                    self.follow(id)?;
                    self.carry_place(id, false)?;
                }
                let now = self.hides(&Known { id, place: &place, title: &title }, was)?;
                self.db.run("update series set private = ?, checked = 1 where id = ?", params![now, id])?;
                if now != was {
                    self.set("changed", "1")?;
                }
                // The old list still says what it's called.
                if now && !was {
                    self.unlist()?;
                }
            }
            self.set("veil", &mark)?;
            // Marking a new chapter can change another series that has it too. Each is only marked once, so this ends.
            if self.private_mark()? == mark {
                return Ok(());
            }
        }
    }
    fn hides(&self, series: &Known, was: bool) -> R<bool> {
        let sql = "select count(*), count(same) from work where part = ?";
        let (all, known) = self.db.one(sql, [series.id], |r| Ok((r.get(0)?, r.get(1)?)))?.unwrap_or((0i64, 0i64));
        let (mild, mut choices): (Vec<_>, Vec<_>) = self.choices(series)?.into_iter().partition(|one| one.mild);
        let mut by = self.goes_by(series.place)?;
        // Keeping a copy from a server never hides another folder that you already share, here or on another device.
        // That's written down, or this folder would look new the next time the index is made.
        if was {
            choices.extend(mild);
        } else if let Some(at) = mild.iter().filter(|one| one.holds && Some(one.id) != by).map(|one| one.at).max() {
            let (about, id) = self.folder_of(series.place);
            let yours = self.said(CHOICE, id)?.is_some_and(|(value, _)| value == HOLDS);
            if by.is_none_or(|by| by == id) && !yours {
                self.says(CHOICE, id, "", at)?;
                self.says(&about, 0, &id.to_string(), at)?;
                by = Some(id);
            }
        }
        // Its name, or most of its chapters: it's one you chose on another device, or before you renamed it.
        let likely = |one: &&Choice| one.holds && (one.named || one.has * 2 > known);
        if by.is_none()
            && let Some(one) = choices.iter().filter(likely).max_by_key(|one| (one.at, one.id))
        {
            self.says(&self.folder_of(series.place).0, 0, &one.id.to_string(), one.at)?;
            by = Some(one.id);
        }
        let said = by.map_or(Ok(None), |id| self.said(CHOICE, id))?;
        if let (Some(id), Some((_, at))) = (by, said.as_ref().filter(|(value, _)| value == HOLDS)) {
            self.point(series.id, id, *at)?;
            return Ok(true);
        }
        // Only what you said about this one counts. Another it went along with says nothing about the rest of its chapters.
        let shared = said.filter(|_| by == Some(self.folder_of(series.place).1)).map_or(-1, |(_, at)| at);
        // Before a chapter is signed we don't know whether it's one of them.
        Ok(choices.iter().any(|one| one.holds && one.at > shared) || (was && known < all))
    }
    /// Whether somebody who isn't you may have this: a page, a signed list, or a part of the shelf they see. If they may
    /// not, they hear the same as if it weren't here.
    pub(crate) fn shows(&self, print: &Print) -> R<bool> {
        // A new chapter can make a previously shared series private. Signing clears checked until veil decides.
        let fits = "release is not null and away < 2 and private = 0 and checked = 1 limit 1";
        let list = format!("select 1 from work join series on series.id = part where release = ? and {fits}");
        let page = format!(
            "select 1 from page join work on work.id = page.work join series on series.id = part where print = ? and {fits}"
        );
        for sql in [list, page] {
            if self.db.one(&sql, [print.as_bytes()], |_| Ok(()))?.is_some() {
                return Ok(true);
            }
        }
        Ok(self.mine(print, false)?.is_some())
    }
}
