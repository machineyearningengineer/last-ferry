//! What a comic of yours says when you publish it, and whether it's yours to publish.
use super::{Shelf, rows::Series, rows::Work};
use crate::{R, answers::hex};
use ferry_core::{Print, format};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

/// What you said about a series of yours when you published it. It's signed with every chapter that has no seal yet.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Says {
    pub(crate) lang: Option<String>,
    pub(crate) people: Option<Vec<String>>,
}

impl Shelf {
    fn says_of(&self, place: &[u8]) -> R<Says> {
        let kept = self.own(&format!("says {}", hex(place)))?;
        Ok(kept.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default())
    }
    /// What to sign about a work: what its file says, and then what you said yourself.
    pub(crate) fn told_to_sign(&self, work: i64) -> R<Option<format::About>> {
        let told = self.told_by(work)?;
        let sql = "select series.place from work join series on series.id = part where work.id = ?";
        let place: Vec<u8> = self.db.one(sql, [work], |r| r.get(0))?.unwrap_or_default();
        let says = self.says_of(&place)?;
        if says == Says::default() {
            return Ok(told);
        }
        let mut told = told.unwrap_or_default();
        told.lang = says.lang.or(told.lang);
        told.people = says.people.or(told.people);
        Ok(Some(told))
    }
    /// Where a work's file is in this folder.
    pub(crate) fn spot_of(&self, work: i64) -> R<String> {
        let place: Option<Vec<u8>> = self.db.one("select place from work where id = ?", [work], |r| r.get(0))?;
        Ok(hex(&place.unwrap_or_default()))
    }
    /// Keeps what you said about a series, and takes back what was signed without it. Whoever calls this signs it again.
    pub(crate) fn say_of(&self, series: &Series, lang: Option<String>, people: Option<Vec<String>>) -> R<()> {
        let was = self.says_of(&series.place)?;
        let says = Says { lang: lang.or(was.lang.clone()), people: people.or(was.people.clone()) };
        if says == was {
            return Ok(());
        }
        let change = self.begin()?;
        self.set(&format!("says {}", hex(&series.place)), &serde_json::to_string(&says)?)?;
        let sql = "select id from work where part = ? and sealed = 0 and \"by\" is not null";
        for work in self.db.all(sql, [series.id], |r| r.get::<_, i64>(0))? {
            self.changes(work)?;
            self.db.run("update work set \"by\" = null, release = null where id = ?", [work])?;
        }
        self.set("changed", "1")?;
        change.commit()
    }
    /// The server these pages came from, even if you share them with friends now.
    pub(crate) fn pages_from(&self, series: &Series, same: &Print) -> R<Option<String>> {
        let sql = "select s.value from yours.fact p cross join yours.fact s
            on s.about = cast('private' as blob) and s.what = 'server' and s.spot = p.spot
            where p.about = ? and p.what = 'private' limit 1";
        let pages = self.db.one(sql, [same.as_bytes()], |r| r.get(0))?;
        Ok(if pages.is_some() { pages } else { self.server_of(&series.place)? })
    }
    /// Somebody else who signed more than half of its pages.
    pub(crate) fn mostly_by(&self, work: &Work, by: &str) -> R<Option<String>> {
        let mine: HashSet<Vec<u8>> =
            self.pages_of(work.id)?.into_iter().map(|page| page.print.as_bytes().to_vec()).collect();
        let sql = "select \"by\" from page cross join work on work.id = page.work where page.print = ?";
        let mut theirs = HashMap::<String, usize>::new();
        for print in &mine {
            // One page can be in several of their chapters, and counts once.
            let signers = self.db.all(sql, [print], |r| r.get::<_, Option<String>>(0))?;
            for other in signers.into_iter().flatten().filter(|one| one != by).collect::<HashSet<_>>() {
                *theirs.entry(other).or_default() += 1;
            }
        }
        Ok(theirs.into_iter().find(|(_, n)| n * 2 > mine.len()).map(|(other, _)| other))
    }
    /// The series with something this key signed, by title.
    pub(crate) fn published_by(&self, by: &str) -> R<Vec<Series>> {
        // Each publisher here has signed something, so one chapter of theirs says which key it is.
        let whose = "select \"by\" from signed cross join work on work.release = signed.print where signed.publisher = ? limit 1";
        let theirs =
            "select work.part from signed cross join work on work.release = signed.print where signed.publisher = ?";
        let mut parts = BTreeSet::<i64>::new();
        for publisher in self.db.all("select id from publisher", [], |r| r.get::<_, i64>(0))? {
            if self.db.one(whose, [publisher], |r| r.get::<_, Option<String>>(0))?.flatten().as_deref() == Some(by) {
                parts.extend(self.db.all(theirs, [publisher], |r| r.get::<_, Option<i64>>(0))?.into_iter().flatten());
            }
        }
        let sql = format!("{} where id = ?", super::rows::SERIES);
        let mut all = vec![];
        for part in parts {
            all.extend(self.db.one(&sql, [part], Series::read)?);
        }
        all.sort_by(|a, b| a.display().cmp(b.display()));
        Ok(all)
    }
}
impl Work {
    /// Who signed it, and who published it before they changed it.
    pub(crate) fn signers(&self) -> (Option<&str>, &str) {
        (self.by.as_deref(), &self.was)
    }
}
