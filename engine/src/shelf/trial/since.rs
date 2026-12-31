//! Which records go together, and whether you did something to them after the script did.
use super::{Fact, Put, Shelf, rank, ranks};
use crate::R;
use rusqlite::{Row, params};

/// The oldest version, what kind of record, and which one.
pub(super) type Beside = (Vec<u8>, String, i64);

impl Put {
    /// Only facts that a script can list, check and put back. The rest belong to their own actions.
    pub(super) fn supported(what: &str) -> Option<&str> {
        matches!(what, "place" | "done" | "mark" | "star" | "fixed" | "way" | "maker").then_some(what)
    }
    pub(super) fn fact(&self, value: &str, at: i64) -> Fact {
        Fact { about: self.about.clone(), what: self.what.clone(), spot: self.spot, value: value.into(), at }
    }
}

impl Shelf {
    /// What this record belongs with: the same thing in every version of what it's about. `mark` tells pages apart.
    /// A choice belongs with the others for the same series.
    pub(super) fn goes_with(&self, put: &Put, mark: i64) -> R<Vec<Beside>> {
        if put.series() {
            // And with itself, because its chapter can have left every series.
            let places = self.reaches(put)?.into_iter().map(|(_, place)| place).chain([put.about.clone()]);
            return Ok(places.map(|place| (place, put.what.clone(), 0)).collect());
        }
        let (kind, at) = match put.what.as_str() {
            "place" | "done" | "fixed" => ("place", 0),
            "mark" => ("mark", mark),
            what => (what, put.spot),
        };
        Ok(self.lines_of(&put.about)?.into_iter().map(|line| (line, kind.into(), at)).collect())
    }
    /// Stars you gave or took off later than this, on a page or a chapter.
    pub(super) fn marks_since(&self, at: i64, back: &[Put]) -> R<Vec<Fact>> {
        let sql = "select about, what, spot, value, at from yours.fact where at > ? and what in ('mark', 'star')";
        let read =
            |r: &Row| Ok(Fact { about: r.get(0)?, what: r.get(1)?, spot: r.get(2)?, value: r.get(3)?, at: r.get(4)? });
        let mut marks = self.db.all(sql, [at], read)?;
        // A newer edition can have its own edit after the corresponding script entry
        // but no later than the script's last change to a different page.
        let sql = "select about, what, spot, value, at from yours.fact where what = 'mark'
            and about = ? and spot = ? and at > ? and at <= ?";
        let mut seen: std::collections::HashSet<_> =
            back.iter().filter(|p| p.what == "mark").map(|p| p.fact(&p.value, p.at)).collect();
        for put in back.iter().filter(|p| p.what == "mark" && p.at < at) {
            for (about, spot) in self.later_pages(&put.about, put.spot)? {
                if let Some(mark) = self.db.one(sql, params![about, spot, put.at, at], read)?
                    && seen.insert(mark.clone())
                {
                    marks.push(mark);
                }
            }
        }
        Ok(marks)
    }
    /// Says these stars again, in the same order, if one of them isn't what you made it any more.
    pub(super) fn say_again(&self, marks: &[Fact]) -> R<()> {
        let sql = "select 1 from yours.fact where about = ? and what = ? and spot = ? and value = ?";
        let mut same = true;
        for f in marks {
            same &= self.db.one(sql, params![f.about, f.what, f.spot, f.value], |_| Ok(()))?.is_some();
        }
        if !same {
            let (times, now) = (ranks(marks.iter().map(|f| f.at)), self.tick()?);
            let all: Vec<_> = marks.iter().map(|f| Fact { at: now + rank(&times, f.at), ..f.clone() }).collect();
            self.write(&all)?;
        }
        Ok(())
    }
    /// Whether you did something here after the script did: to this record, or to your place in any version.
    pub(super) fn since(&self, put: &Put, all: &[Put]) -> R<bool> {
        if self.is_now(put)? != Some((put.value.clone(), put.at)) {
            return Ok(true);
        }
        if put.series() {
            return Ok(self.choices_changed(put)? || self.chose_right_after(&put.what, all)?);
        }
        if !["place", "done"].contains(&put.what.as_str()) {
            return Ok(false);
        }
        // A version that came since has the time of the one it was brought from, until you read on in it.
        // A bookmark or another chapter can have the same timestamp as a later read.
        // Only the same kind of progress in this line of editions can be inherited from the script.
        let sql =
            "select what, at from yours.fact where about = ? and what in ('place', 'done') and spot = 0 and +at > ?";
        let line = self.in_line(&put.about)?;
        for about in &line {
            let later =
                self.db.all(sql, params![about, put.at], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            for (what, at) in later {
                if !all.iter().any(|p| p.at == at && p.what == what && line.contains(&p.about)) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
