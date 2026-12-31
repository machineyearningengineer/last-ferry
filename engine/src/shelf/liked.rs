//! What you say about a whole series: which way it goes, how its pages pair up, whose edition you stay with, whether you liked it, and your own tags.
//!
//! It's written on the series' first work, because a folder can have another name on another device, and any of its works will
//! do to find it again. It's written on its name too, because that work may be removed once you've read it.
use super::{Fact, Shelf, rows::Series};
use crate::{
    R,
    about::Kind,
    find::{fold, plain},
};
use ferry_core::Print;
use rusqlite::{Row, params};
use std::{collections::BTreeMap, sync::LazyLock};

pub(crate) mod batch;

/// The ones with one answer each, which the index has a column for.
const ONE: [&str; 8] = ["way", "pairs", "maker", "rating", "nickname", "byline", "synopsis", "jacket"];
const TAG: &str = "tag";
/// Everything of this kind. Another part of Ferry that says what goes in a file or a pack asks here.
pub(crate) const WHAT: [&str; 11] =
    ["way", "pairs", "maker", "rating", TAG, "nickname", "retitle", "renumber", "byline", "synopsis", "jacket"];
static FIELDS: LazyLock<String> = LazyLock::new(|| WHAT.map(|field| format!("'{field}'")).join(", "));
/// Signing can identify the pages after the scan ordered the chapters. Apply choices made before they arrived.
pub(super) static RECHECK: LazyLock<String> = LazyLock::new(|| {
    format!(
        "update series set checked = 0, stale = stale or exists(
        select 1 from yours.fact where about = ? and what in ({})
    ) where id = (select part from work where id = ?)",
        *FIELDS
    )
});
/// The longest tag, in letters.
const LONG: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Rating {
    Loved,
    Liked,
    No,
}
impl Rating {
    pub(crate) const ALL: [Rating; 3] = [Rating::Loved, Rating::Liked, Rating::No];
    pub(crate) fn name(self) -> &'static str {
        ["loved", "liked", "no"][self as usize]
    }
    pub(crate) fn read(name: &str) -> Option<Rating> {
        Rating::ALL.into_iter().find(|one| one.name() == name)
    }
}

/// A tag as it's shown, if it can be one. Many programs put commas between tags, so there can't be one inside.
pub(crate) fn tag(said: &str) -> Option<String> {
    let word = |c: char| c.is_whitespace() || c.is_control();
    let tag = said.split(word).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    (!fold(&tag).is_empty() && !tag.contains(',') && tag.chars().count() <= LONG).then_some(tag)
}
/// A number that JSON can carry. However you write a tag, it's the same one.
fn number(folded: &str) -> i64 {
    let print = Print::of(&[b"tag ", folded.as_bytes()].concat());
    print.as_bytes().iter().take(6).fold(1, |id, byte| id * 256 + i64::from(*byte))
}
/// What a series' name is known by. Nothing, if it has none.
fn known(title: &str) -> Option<Vec<u8>> {
    let title = plain(title);
    (!title.is_empty()).then(|| Print::of(&[b"series name ", title.as_bytes()].concat()).as_bytes().to_vec())
}

/// The latest answer to each question, and when it was given.
type Told = BTreeMap<(String, i64), (i64, String)>;

impl Shelf {
    pub(super) fn choose(&self, series: &Series, what: &str, spot: i64, value: &str) -> R<()> {
        let sql = "select same from work where part = ? and same is not null order by spot limit 1";
        let first: Vec<u8> = self.db.one(sql, [series.id], |r| r.get(0))?.ok_or("run `ferry look` first")?;
        let at = self.tick()?;
        // A script can only choose for works it can list and undo, never for a future series with the same name.
        let name = if self.is_trial()? { None } else { known(&series.title) };
        for about in [Some(first.clone()), name].into_iter().flatten() {
            self.keep(&Fact { about, what: what.into(), spot, value: value.into(), at })?;
        }
        let sql = "select distinct part from work where same = ?";
        self.db.all(sql, [first], |r| r.get(0))?.into_iter().try_for_each(|id| self.chosen(id))
    }
    /// What was said about a series. Its name only counts while nothing else here is called that.
    fn told_of(&self, series: i64) -> R<Told> {
        let what = &*FIELDS;
        let read = |r: &Row| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?)));
        let sql = format!(
            "select what, yours.fact.spot, at, value from work join yours.fact on about = same and what in ({what}) where part = ?"
        );
        let mut all: Vec<((String, i64), (i64, String))> = self.db.all(&sql, [series], read)?;
        if let Some(about) = self.unique_title(series)? {
            let sql = format!("select what, spot, at, value from yours.fact where about = ? and what in ({what})");
            all.extend(self.db.all(&sql, [about], read)?);
        }
        let mut told = Told::new();
        for (which, said) in all {
            let old = told.entry(which).or_insert_with(|| said.clone());
            if said > *old {
                *old = said;
            }
        }
        Ok(told)
    }
    /// A fallback for a choice whose first chapter has since left this shelf.
    pub(super) fn unique_title(&self, series: i64) -> R<Option<Vec<u8>>> {
        let title: Option<String> = self.db.one("select title from series where id = ?", [series], |r| r.get(0))?;
        let Some(title) = title else { return Ok(None) };
        let sql = "select distinct part from name where folded = ? and kind = ? limit 2";
        let named = self.db.all(sql, params![fold(&title), Kind::Series as i64], |r| r.get::<_, i64>(0))?;
        Ok(known(&title).filter(|_| named.iter().all(|part| *part == series)))
    }
    /// Copies the latest choices for a series into the index.
    pub(super) fn chosen(&self, series: i64) -> R<()> {
        let mut told = self.told_of(series)?;
        for what in ONE {
            let value = told.remove(&(what.to_string(), 0)).map(|(_, value)| value).unwrap_or_default();
            let sql = format!("update series set {what} = ?1 where id = ?2 and {what} <> ?1");
            if self.db.run(&sql, params![value, series])? > 0 {
                match what {
                    "nickname" => self.personal_name(series, &value, Kind::Also)?,
                    "byline" => self.personal_name(series, &value, Kind::Person)?,
                    _ => {}
                }
            }
        }
        let mut tags = BTreeMap::new();
        for ((what, _), (_, value)) in told {
            let (yours, said) = match value.split_at_checked(1) {
                Some(("+", said)) => (1, said),
                Some(("-", said)) => (-1, said),
                _ => continue,
            };
            if let Some(tag) = tag(said).filter(|_| what == TAG) {
                tags.insert(fold(&tag), (yours, tag));
            }
        }
        let sql = "select id, folded, yours from name where part = ? and kind = ?";
        let read = |r: &Row| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?));
        for (id, folded, was) in self.db.all(sql, params![series, Kind::Tag as i64], read)? {
            let yours = tags.remove(&folded).map_or(0, |(yours, _)| yours);
            if yours != was {
                self.db.run("update name set yours = ? where id = ?", [yours, id])?;
            }
        }
        for (folded, (_, tag)) in tags.into_iter().filter(|(_, (yours, _))| *yours > 0) {
            let id = self.name_it(series, Kind::Tag, &tag, &folded)?;
            self.db.run("update name set yours = 1 where id = ?", [id])?;
        }
        Ok(())
    }
    /// The series that something said about a whole series is about, by any of its works or by its name. `names` is worked
    /// out once, if it's needed.
    pub(super) fn meant(&self, about: &[u8], names: &mut Option<BTreeMap<Vec<u8>, Vec<i64>>>) -> R<Vec<i64>> {
        let mut all = self.db.all("select part from work where same = ?", [about], |r| r.get(0))?;
        if names.is_none() {
            let mut some: BTreeMap<_, Vec<_>> = BTreeMap::new();
            let read = |r: &Row| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?));
            for (id, title) in self.db.all("select id, title from series", [], read)? {
                known(&title).into_iter().for_each(|about| some.entry(about).or_default().push(id));
            }
            *names = Some(some);
        }
        all.extend(names.as_ref().and_then(|names| names.get(about)).into_iter().flatten());
        Ok(all)
    }
    /// Everything that's said `what`, and what it says. Not what was taken back.
    pub(crate) fn told_with(&self, what: &'static str) -> R<Vec<(Vec<u8>, String)>> {
        // Written out, so SQLite can see which index is meant.
        let sql = format!("select about, value from yours.fact where what = '{what}' and value <> ''");
        self.db.all(&sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
    }
    pub(crate) fn hear_one(&self, fact: &Fact) -> R<()> {
        self.keep(fact).map(drop)
    }
    pub(super) fn choice(&self, series: &Series, what: &str) -> R<Option<String>> {
        self.choice_at(series.id, what)
    }
    pub(super) fn choice_at(&self, id: i64, what: &str) -> R<Option<String>> {
        let sql = format!("select {what} from series where id = ? and {what} <> ''");
        self.db.one(&sql, [id], |r| r.get(0))
    }
    pub(crate) fn rate(&self, series: &Series, rating: Option<Rating>) -> R<()> {
        self.choose(series, "rating", 0, rating.map_or("", Rating::name))
    }
    /// Puts a tag on a series or takes it off, and says whether that changed anything. One that the comic came with is only
    /// hidden, because no file changes.
    pub(crate) fn tag(&self, series: &Series, tag: &str, off: bool) -> R<bool> {
        let folded = fold(tag);
        let sql = "select shown, yours, exists(select 1 from said where name = name.id) from name where part = ? and kind = ? and folded = ?";
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?));
        let is = self.db.one(sql, params![series.id, Kind::Tag as i64, folded], read)?;
        if is.as_ref().is_some_and(|(_, yours, _)| *yours >= 0) != off {
            return Ok(false);
        }
        let value = match is {
            Some((shown, _, true)) if off => format!("-{shown}"),
            _ if off => String::new(),
            _ => format!("+{tag}"),
        };
        self.choose(series, TAG, number(&folded), &value)?;
        Ok(true)
    }
    /// Every tag there is and how many series have it, the most used first.
    pub(crate) fn tags(&self) -> R<Vec<(String, u64)>> {
        let sql = "select min(shown), count(*) from name where kind = ? and yours >= 0 group by folded";
        let read = |r: &Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64));
        let mut all = self.db.all(sql, [Kind::Tag as i64], read)?;
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        Ok(all)
    }
}

#[cfg(test)]
mod tests;
