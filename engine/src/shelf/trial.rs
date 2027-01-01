//! Changes to your own records that are tried on a copy first. What's different afterwards is the whole list, however it
//! came about, so a list can't leave something out. Then it's written here in one go, or not at all.
use super::{
    Fact, Shelf, db, own,
    shown::{flat, shown},
    yours::WHEN,
};
use crate::{
    R,
    answers::{hex, unhex},
    disk,
};
use choice::Choice;
use ferry_core::Print;
use rusqlite::{Row, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

/// Written in a copy, so nothing outside it is touched.
const TRIAL: &str = "trial";
/// Which page this device is on. It follows from reading here, and a script isn't you reading.
const NOW: &str = "now";
const ELSEWHERE: &str = "Something that isn't on this shelf";
type Bytes = Option<Vec<u8>>;

/// One record, how it was and how it will be.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Put {
    pub(crate) about: Vec<u8>,
    pub(crate) what: String,
    pub(crate) spot: i64,
    /// Nothing, if there never was one.
    pub(crate) was: Option<(String, i64)>,
    /// What that said, or nothing. A choice for a whole series has `over` instead.
    pub(crate) old: String,
    pub(crate) value: String,
    /// When it was written. In a list that's still waiting, this only says what comes before what.
    pub(crate) at: i64,
    /// Every series this chooses for, and what each one had.
    over: Vec<(Vec<u8>, String)>,
    /// For a choice, what undo has to say again: about what, the choice, and when it was made.
    back: Vec<Choice>,
    /// And every choice in each series that would reach, just after the script. Undo only happens if that's still so.
    then: choice::Written,
}
impl Put {
    pub(crate) fn json(&self) -> Value {
        let mut row = json!({
            "about": hex(&self.about), "what": self.what, "spot": self.spot, "was": self.was,
            "old": self.old, "value": self.value, "at": self.at,
            "over": self.over.iter().map(|(place, was)| json!([hex(place), was])).collect::<Vec<_>>(),
            "back": choice::json(&self.back)
        });
        self.then.add_to(&mut row);
        row
    }
    /// It says what it said before, and only its time is new. Another version of the chapter may have brought it along.
    fn quiet(&self) -> bool {
        if self.series() {
            return !self.over.is_empty() && self.over.iter().all(|(_, was)| *was == self.value);
        }
        self.old == self.value
    }
    /// Chosen for a whole series.
    fn series(&self) -> bool {
        matches!(self.what.as_str(), "way" | "maker")
    }
    pub(crate) fn read(v: &Value) -> Option<Put> {
        let what = Self::supported(v["what"].as_str()?)?;
        let was = match &v["was"] {
            Value::Null => None,
            was => Some((was[0].as_str()?.into(), was[1].as_i64()?)),
        };
        let over = |v: &Value| Some((unhex(v[0].as_str()?)?, v[1].as_str()?.into()));
        Some(Put {
            about: unhex(v["about"].as_str()?)?,
            what: what.into(),
            spot: v["spot"].as_i64()?,
            was,
            old: v["old"].as_str()?.into(),
            value: v["value"].as_str()?.into(),
            at: v["at"].as_i64()?,
            over: v["over"].as_array()?.iter().map(over).collect::<Option<_>>()?,
            back: choice::read(&v["back"])?,
            then: choice::Written::read(v)?,
        })
    }
}

impl Shelf {
    /// Copies what's remembered about this folder into another home, and does what Ferry had still to do. The comics stay.
    pub(crate) fn copy_to(&self, home: &Path) -> R<Shelf> {
        disk::make(home)?;
        let home = &home.canonicalize()?;
        let called = own::called(home, &self.root);
        self.db.copy(&home.join(format!("{called}-{}.db", db::shape())))?;
        let copy = Shelf::open(home, &self.root)?;
        copy.db.run("update yours.choice set shelf = ? where shelf = ?", [&called, &self.called])?;
        copy.leave_stats()?;
        copy.set(TRIAL, "1")?;
        copy.veil()?;
        Ok(copy)
    }
    pub(crate) fn is_trial(&self) -> R<bool> {
        Ok(self.own(TRIAL)?.is_some())
    }
    /// Closes a home that's about to be deleted.
    pub(crate) fn close(home: &Path) {
        db::IDLE.close(home);
    }
    /// What's different in this copy since `before`, in the order it was done.
    pub(crate) fn puts(&self, before: Vec<Fact>, live: &Shelf) -> R<Vec<Put>> {
        let key = |f: &Fact| (f.about.clone(), f.what.clone(), f.spot);
        let before: HashMap<_, _> = before.into_iter().map(|f| (key(&f), (f.value, f.at))).collect();
        let mut all = vec![];
        let new = |f: &Fact| before.get(&key(f)).is_none_or(|(_, at)| *at != f.at);
        self.level(self.facts()?.into_iter().filter(new).map(|f| f.about).collect())?;
        for f in self.facts()?.into_iter().filter(|f| f.what != NOW && f.what != WHEN) {
            let was = before.get(&key(&f)).cloned();
            if was.as_ref().is_some_and(|(_, at)| *at == f.at) {
                continue;
            }
            if Put::supported(&f.what).is_none() {
                return Err("That change can’t be put back by a script".into());
            }
            if !f.fits() {
                return Err("One of those changes is too long to keep".into());
            }
            let old = was.as_ref().map_or(String::new(), |(value, _)| value.clone());
            let Fact { about, what, spot, value, at } = f;
            let (over, back, then) = (vec![], vec![], choice::Written::default());
            let mut put = Put { about, what, spot, was, old, value, at, over, back, then };
            put.over = live.over(&put)?;
            all.push(put);
        }
        // One that's quiet is only kept beside one that isn't. The times say which version has the last word, so without it
        // undo could put back the wrong page.
        let mut loud = HashSet::new();
        for put in all.iter().filter(|p| !p.quiet()) {
            loud.extend(self.goes_with(put, 0)?);
        }
        let mut kept = vec![];
        for put in all {
            if !put.quiet() || self.goes_with(&put, 0)?.iter().any(|one| loud.contains(one)) {
                kept.push(put);
            }
        }
        let mut all = kept;
        all.sort_by(|a, b| (a.at, &a.about, &a.what, a.spot).cmp(&(b.at, &b.about, &b.what, b.spot)));
        Ok(all)
    }
    fn is_now(&self, put: &Put) -> R<Option<(String, i64)>> {
        let sql = "select value, at from yours.fact where about = ? and what = ? and spot = ?";
        self.db.one(sql, params![put.about, put.what, put.spot], |r| Ok((r.get(0)?, r.get(1)?)))
    }
    fn work_for(&self, put: &Put) -> R<Option<super::Work>> {
        let Ok(same) = <[u8; 32]>::try_from(put.about.as_slice()) else { return Ok(None) };
        Ok(self.like(&Print::from_bytes(same))?.into_iter().next())
    }
    fn write(&self, all: &[Fact]) -> R<()> {
        if self.heard(all)? != all.len() {
            return Err("Some of those changes couldn't be written, so none were".into());
        }
        Ok(())
    }
    /// Uses up the list that's waiting, and writes these records. All of it happens, or none of it. `still` has the last
    /// word on whether everything is as it was.
    pub(crate) fn approve(&self, waiting: &str, all: &[Put], still: impl FnOnce() -> R<()>) -> R<()> {
        let change = self.begin()?;
        if self.own("script")?.as_deref() != Some(waiting) {
            return Err("That list isn't waiting any more. Run `ferry approve FOLDER` to see what is".into());
        }
        for put in all {
            if self.work_for(put)?.is_none() || self.is_now(put)? != put.was || self.over(put)? != put.over {
                let mut what = self.listed(std::slice::from_ref(put))?.join("; ");
                if let Some(work) = self.work_for(put)?.filter(|_| what.is_empty()) {
                    what = self.told_apart()?.work(&work)?;
                }
                let what = if what.is_empty() { "something that isn't on this shelf" } else { &what };
                return Err(format!("Nothing was done. This changed since the script was tried: {what}").into());
            }
        }
        still()?;
        // Written now, one after the other. What was done at the same moment still is, because that's how one version of a
        // chapter knows that it has what another one has.
        let (times, now) = (ranks(all.iter().map(|p| p.at)), self.tick()?);
        let mut done: Vec<Put> = all.iter().map(|p| Put { at: now + rank(&times, p.at), ..p.clone() }).collect();
        for put in done.iter_mut().filter(|put| put.series()) {
            put.back = self.to_say_again(put)?;
        }
        // What Ferry had still to do by itself, for another folder or a new version, isn't the script's doing.
        self.level(all.iter().map(|p| p.about.clone()).collect())?;
        self.veil()?;
        let before: HashSet<_> = self.facts()?.into_iter().collect();
        self.write(&done.iter().map(|p| p.fact(&p.value, p.at)).collect::<Vec<_>>())?;
        for put in done.iter_mut().filter(|put| put.series()) {
            put.then = self.all_written(put)?;
        }
        // A version that came since then would get your place too, and that's not on the list.
        let ours: HashSet<_> = done.iter().map(|p| p.fact(&p.value, p.at)).collect();
        if self.facts()?.iter().any(|f| !before.contains(f) && !ours.contains(f)) {
            return Err("Nothing was done. It would change more now than when the script was tried".into());
        }
        self.set("script", "")?;
        // A list with none of your records in it leaves the last undo alone.
        if !done.is_empty() {
            self.set("undo", &Value::from(done.iter().map(Put::json).collect::<Vec<_>>()).to_string())?;
        }
        change.finish()
    }
    /// Puts back what the last approved script changed, but not what changed again since. Says how many of each,
    /// counted as they're listed.
    pub(crate) fn put_back_all(&self) -> R<(usize, usize)> {
        let change = self.begin()?;
        let kept: Value = serde_json::from_str(&self.own("undo")?.filter(|s| !s.is_empty()).unwrap_or("[]".into()))?;
        let all: Option<Vec<Put>> = kept.as_array().into_iter().flatten().map(Put::read).collect();
        let (mut back, mut left) = (vec![], vec![]);
        let (all, mut since) = (all.ok_or("I can't read what the last script changed")?, HashSet::new());
        let newest = all.iter().map(|p| p.at).max().unwrap_or_default();
        for put in &all {
            if self.since(put, &all)? {
                since.extend(self.goes_with(put, put.at)?);
            }
        }
        // One bookmark has the same time in every version, but not always the same page. If you read on in one version of a chapter, the others stay as they are too, or they'd take you back.
        for put in all {
            let changed = self.goes_with(&put, put.at)?.iter().any(|one| since.contains(one));
            if changed { left.push(put) } else { back.push(put) }
        }
        // Choices that cancel each other out aren't listed, but leaving them alone is still said.
        let count = (self.listed(&back)?.len(), self.listed(&left)?.len().max(usize::from(!left.is_empty())));
        // In the order it was first written, so an older version of a chapter doesn't get the last word over a newer one.
        let was = |put: &Put| put.was.as_ref().map_or(-1, |(_, at)| *at);
        let times = ranks(back.iter().map(was).chain(back.iter().flat_map(|p| p.back.iter().map(|(.., at)| *at))));
        let mut facts = vec![];
        let last = back.iter().map(|p| p.at).max().unwrap_or_default();
        for put in back.iter().filter(|put| !put.series()) {
            // Only just later than what it takes back. If you read on with another device since, that's later still.
            let at = last + 1 + rank(&times, was(put));
            if let Some((_, was)) = put.was.as_ref().filter(|_| put.what == "place" && !put.old.is_empty()) {
                facts.push(Fact { what: WHEN.into(), ..put.fact(&self.when(&put.about, *was)?.to_string(), at) });
                // What was fixed is said for as long as it has the same time as your place.
                let sql = "select value from yours.fact where about = ? and what = 'fixed' and spot = 0 and at = ?";
                let fixed = self.db.one(sql, params![put.about, was], |r| r.get::<_, String>(0))?;
                facts.extend(fixed.map(|pages| Fact { what: "fixed".into(), ..put.fact(&pages, at) }));
            }
            facts.push(put.fact(&put.old, at));
        }
        let choices: BTreeSet<_> = back.iter().flat_map(|p| p.back.iter().map(move |one| (&p.what, one))).collect();
        for (what, (about, value, at)) in choices {
            let at = last + 1 + rank(&times, *at);
            facts.push(Fact { about: about.clone(), what: what.clone(), spot: 0, value: value.clone(), at });
        }
        let marks = self.marks_since(newest, &back)?;
        self.write(&facts)?;
        self.say_again(&marks)?;
        self.set("undo", "")?;
        change.finish()?;
        Ok(count)
    }

    /// Everything on the shelf and everything you chose for it. If this is the same, an action that was listed earlier
    /// still means the same thing.
    pub(crate) fn stands(&self) -> R<Print> {
        let mut all: Vec<(Bytes, Bytes, i64)> = vec![];
        for sql in [
            "select place, release, away from work order by place",
            "select cast(name as blob), cast(value as blob), 0 from yours.choice where shelf = ?1
             and name in ('limit', 'name', 'notes', 'paused', 'public', 'sites') order by name",
            "select about, cast(value as blob), at from yours.fact where what = 'gone' and value <> '' order by at",
            "select about, cast(value as blob), at from yours.fact where what = 'private' order by spot, about",
            "select about, cast(value as blob), 0 from yours.fact where what = 'name' and value <> '' order by about",
            "select f.about, cast(f.what || f.spot || ' ' || f.value as blob), f.at from yours.fact e cross join yours.fact f
             on f.about = e.about where e.what = 'entry'",
        ] {
            let read = |r: &Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
            let with: &[&str] = if sql.contains("?1") { &[&self.called] } else { &[] };
            all.extend(self.db.all(sql, rusqlite::params_from_iter(with), read)?);
            all.push((None, None, -1));
        }
        Ok(Print::of(format!("{all:?}").as_bytes()))
    }
    /// These changes, a line for each. Your place and whether you finished are one line.
    pub(crate) fn listed(&self, all: &[Put]) -> R<Vec<String>> {
        let (mut lines, mut names) = (vec![], self.told_apart()?);
        for put in all {
            if put.series() {
                lines.extend(self.chooses(put, all, &names)?);
                continue;
            }
            let of = |what| all.iter().find(|p| p.about == put.about && p.what == what);
            // Your place says it, if either of them changed.
            let told = put.what == "place" && of("done").is_some_and(|done| !done.quiet());
            if put.quiet() && !told || put.what == "done" && of("place").is_some() {
                continue;
            }
            let work = self.work_for(put)?;
            let done_now = work.as_ref().is_some_and(|w| w.at.done);
            let name = work.as_ref().map(|work| names.work(work)).transpose()?.unwrap_or_else(|| ELSEWHERE.into());
            let (was, now) = (put.old.as_str(), put.value.as_str());
            let or = |text: &str, none: &str| if text.is_empty() { none.into() } else { shown(text) };
            let line = match put.what.as_str() {
                "place" => {
                    let (before, after) =
                        of("done").map_or((done_now, done_now), |d| (!d.old.is_empty(), !d.value.is_empty()));
                    let at = |page: &str, done| match (page, done) {
                        ("", _) => "not started".into(),
                        (page, true) => format!("page {}, finished", flat(page)),
                        (page, false) => format!("page {}", flat(page)),
                    };
                    format!("{} → {}", at(was, before), at(now, after))
                }
                "done" => if now.is_empty() { "finished → not finished" } else { "not finished → finished" }.into(),
                "mark" if now.is_empty() => format!("takes the star off page {}", put.spot),
                "mark" => format!("stars page {}", put.spot),
                "star" => if now.is_empty() { "takes the star off" } else { "stars all of it" }.into(),
                "fixed" if now.is_empty() => "stops saying which pages were fixed".into(),
                "fixed" => format!("says these pages were fixed: {}", flat(now)),
                what => format!("{} {}: {} → {}", flat(what), put.spot, or(was, "nothing"), or(now, "nothing")),
            };
            lines.push(format!("{name}: {line}"));
        }
        Ok(lines)
    }
}

fn ranks(times: impl Iterator<Item = i64>) -> Vec<i64> {
    times.collect::<BTreeSet<_>>().into_iter().collect()
}
/// How many of the times are earlier than this one.
fn rank(times: &[i64], at: i64) -> i64 {
    times.partition_point(|time| *time < at) as i64
}

/// A folder of its own for one trial, deleted when it's over.
pub(crate) struct Away {
    pub(crate) home: PathBuf,
}
impl Drop for Away {
    fn drop(&mut self) {
        Shelf::close(&self.home);
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

mod choice;
mod since;
#[cfg(test)]
mod tests;
