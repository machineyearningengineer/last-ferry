//! What another reading app may see, and the files behind it.
use super::{
    Shelf,
    rows::{Found, Series, Stamp, WORK, Work, path},
};
use crate::R;
use ferry_core::Print;
use rusqlite::params;
use std::path::PathBuf;

/// Who's asking. What they may not see is left out before anything is counted, so it never takes the place of what they may.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Sees {
    #[default]
    You,
    App {
        private: bool,
    },
}
impl Sees {
    /// Which series, in the words of the index.
    pub(super) fn series(self) -> &'static str {
        match self {
            Sees::You => "1",
            Sees::App { private: true } => "saved > 0",
            Sees::App { private: false } => "saved > 0 and private = 0 and checked = 1",
        }
    }
    /// The same, for something that's `part` of one.
    fn part(self) -> String {
        match self {
            Sees::You => "1".into(),
            Sees::App { .. } => format!("exists(select 1 from series where series.id = part and {})", self.series()),
        }
    }
    /// Only names of series they may see.
    pub(super) fn names(self) -> String {
        format!("yours >= 0 and {}", self.part())
    }
}

impl Shelf {
    /// Whether an app may see this series. Until it's worked out whether something new is private, it is.
    pub(crate) fn app_sees(&self, series: &Series, private: bool) -> R<bool> {
        let sql = "select 1 from series where id = ? and (? or private = 0 and checked = 1)";
        Ok(self.db.one(sql, params![series.id, private], |_| Ok(()))?.is_some())
    }
    /// The chapter with these pages, if it's here and the app may see it.
    pub(crate) fn book(&self, same: &Print, private: bool) -> R<Option<Work>> {
        let sql = format!(
            "{WORK} where same = ?1 and away = 0 and (?2 or exists(select 1 from series where series.id = part and private = 0 and checked = 1)) order by id limit 1"
        );
        self.db.one(&sql, params![same.as_bytes(), private], Work::read)
    }
    /// Whether this chapter is only out of an app's sight until it's worked out if its series is private.
    pub(crate) fn app_waits(&self, same: &Print) -> R<bool> {
        let sql = "select 1 from work where same = ? and away = 0
            and exists(select 1 from series where series.id = part and private = 0 and checked = 0) limit 1";
        Ok(self.db.one(sql, [same.as_bytes()], |_| Ok(()))?.is_some())
    }
    /// Whether there's a page of it that an app can show.
    pub(super) fn app_opens(&self, work: &Work) -> R<bool> {
        Ok(work.here() && work.same().is_some() && !self.pictures(work)?.is_empty())
    }
    /// The pages an app can show, in order, and where each one is in Ferry's own count.
    pub(crate) fn pictures(&self, work: &Work) -> R<Vec<(u32, Found)>> {
        let all = (1..).zip(self.pages_of(work.id)?);
        Ok(all.filter(|(_, page)| page.opens()).collect())
    }
    /// When you were last in a chapter, in seconds since 1970.
    pub(crate) fn read_at(&self, work: &Work) -> Option<i64> {
        work.seen.map(|at| at / 1000)
    }
    /// The one file a chapter is, if it's a CBZ that isn't known to be damaged.
    pub(crate) fn whole(&self, work: &Work) -> R<Option<(PathBuf, Stamp)>> {
        let sql = "select path, size, changed, touched, inode, hurt from file where work = ? limit 2";
        let read = |r: &rusqlite::Row| Ok((self.root.join(path(r, 0)?), Stamp::read(r, 1)?, r.get::<_, bool>(5)?));
        let mut all = self.db.all(sql, [work.id], read)?;
        let Some((at, stamp, false)) = all.pop().filter(|_| all.is_empty()) else { return Ok(None) };
        let zip = at.extension().is_some_and(|end| end.eq_ignore_ascii_case("cbz") || end.eq_ignore_ascii_case("zip"));
        Ok(zip.then_some((at, stamp)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Sift,
        filter::Asks,
        tests::{Temp, holds, stamp},
    };
    use super::*;
    use std::path::Path;

    const APP: Sees = Sees::App { private: false };

    /// A series for each name, with one chapter you've begun. The private ones were read last, so they'd all come first.
    fn shelf(t: &Temp, all: &[(String, bool)]) -> R<Shelf> {
        let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
        let change = shelf.begin()?;
        for (n, (name, _)) in (0u32..).zip(all) {
            shelf.save(Path::new(&format!("/comics/{name}/Chapter 1.cbz")), stamp(1), &holds(&[n * 2, n * 2 + 1]))?;
        }
        shelf.settle()?;
        for (id, (_, private)) in (1u32..).zip(all) {
            let sql = "update series set seen = ?1 + ?2 * 10000, private = ?2 where id = ?1";
            shelf.db.run(sql, params![id, private])?;
        }
        shelf.db.run("update work set seen = 1, page = 1, same = randomblob(32)", [])?;
        change.finish()?;
        Ok(shelf)
    }

    #[test]
    fn what_an_app_may_not_see_never_takes_the_place_of_what_it_may() -> R<()> {
        let t = Temp::new();
        // More private names than are looked at for one question, and every one of them sorts first.
        let private = (0..1050).map(|n| (format!("Harbour {n:04}"), true));
        let public = (0..12).map(|n| (format!("Harbour lights {n:02}"), false));
        let shelf = shelf(&t, &private.chain(public).collect::<Vec<_>>())?;
        let found = |words, sees| -> R<usize> { Ok(shelf.find_for(words, 50, sees)?.0.len()) };
        assert_eq!(found("harbour", APP)?, 12);
        assert_eq!(found("arbour", APP)?, 12, "from the middle of a name");
        assert_eq!(found("harbuor lihgts", APP)?, 12, "misspelt");
        assert_eq!(found("harbour", Sees::App { private: true })?, 50);
        assert_eq!(found("harbour", Sees::You)?, 50);
        assert_eq!(shelf.reading_for(50, APP)?.len(), 12);
        assert_eq!(shelf.reading_for(50, Sees::App { private: true })?.len(), 50);
        Ok(())
    }
    #[test]
    fn nor_does_it_when_mihon_searches() -> R<()> {
        let t = Temp::new();
        let private = (0..1050).map(|n| (format!("Harbour {n:04}"), true));
        let public = (0..12).map(|n| (format!("Harbour lights {n:02}"), false));
        let shelf = shelf(&t, &private.chain(public).collect::<Vec<_>>())?;
        let found = |words: &str, private| -> R<usize> {
            let asks = Asks { words: words.into(), ..Asks::default() };
            let said = crate::komga::list(&shelf, Sift { asks, ..Sift::default() }, 0, private)?;
            Ok(said["content"].as_array().map_or(0, Vec::len))
        };
        assert_eq!(found("harbour", false)?, 12);
        assert_eq!(found("arbour", false)?, 12, "from the middle of a name");
        assert_eq!(found("harbour", true)?, 50);
        Ok(())
    }
    #[test]
    fn a_private_name_doesnt_stop_a_guess() -> R<()> {
        let t = Temp::new();
        let shelf = shelf(&t, &[("Harbour lihgts".into(), true), ("Harbour lights".into(), false)])?;
        let names = |sees| -> R<_> {
            let (hits, guess) = shelf.find_for("harbour lihgts", 50, sees)?;
            Ok((hits.into_iter().map(|hit| hit.series.title).collect::<Vec<_>>(), guess))
        };
        assert_eq!(names(Sees::You)?, (vec!["Harbour lihgts".into()], false));
        assert_eq!(names(APP)?, (vec!["Harbour lights".into()], true));
        Ok(())
    }
}
