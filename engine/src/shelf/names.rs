//! What everything is called, and finding it again. The work done depends on what was typed, not on how big the shelf is.
pub(super) mod letters;
use super::{Shelf, bytes, chapters::Chapter, rows::Series, shown_to::Sees};
use crate::{
    R,
    about::{self, About, Kind},
    answers::hex,
    chapter,
    find::{Fit, eligible, fit, fold, guess, latin, needed, pieces, query, reading},
};
use ferry_core::{Print, format};
use rusqlite::{Row, params};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
    fs,
    path::Path,
};

/// The most names worth looking at for one question.
const FAR: usize = 1000;
/// How many of those are compared letter by letter when nothing fits.
const NEAR: usize = 200;

/// A series that was found, and which of its names did it.
pub(crate) struct Hit {
    pub(crate) series: Series,
    pub(crate) kind: Kind,
    pub(crate) name: String,
    /// The work, if that's what was found.
    pub(crate) release: Option<Print>,
}
struct Name {
    id: i64,
    part: i64,
    kind: Kind,
    shown: String,
    folded: String,
}
const NAME: &str = "select id, part, kind, shown, folded from name";
impl Name {
    fn read(r: &Row) -> rusqlite::Result<Name> {
        let kind = Kind::ALL.get(usize::from(r.get::<_, u8>(2)?)).copied().unwrap_or(Kind::Tag);
        Ok(Name { id: r.get(0)?, part: r.get(1)?, kind, shown: r.get(3)?, folded: r.get(4)? })
    }
}
impl Shelf {
    /// Writes down what a work says about itself, in place of what it said before.
    pub(super) fn describe(&self, work: i64, about: Option<&About>) -> R<()> {
        let told = about.cloned().unwrap_or_default();
        let sql = "update work set leftward = ?, blurb = ?, date = ? where id = ?";
        self.db.run(sql, params![told.leftward, told.blurb, told.date, work])?;
        // If it says something else now, it's signed again. A publisher's own seal stays as it is.
        let sign = told.to_sign().map(|told| serde_json::to_string(&told)).transpose()?.unwrap_or_default();
        if self.db.run("update work set told = ?1 where id = ?2 and told <> ?1", params![sign, work])? > 0 {
            if self.db.one("select 1 from work where id = ? and sealed = 0", [work], |_| Ok(()))?.is_some() {
                self.changes(work)?;
            }
            let sql =
                "update work set \"by\" = null, release = null where id = ? and sealed = 0 and \"by\" is not null";
            if self.db.run(sql, [work])? > 0 {
                self.set("changed", "1")?;
            }
        }
        self.on_sites(work, &told.links)?;
        self.call(work, about)
    }
    /// What a work says about itself, to put in its signed list.
    pub(crate) fn told_by(&self, work: i64) -> R<Option<format::About>> {
        let told: Option<String> = self.db.one("select told from work where id = ?", [work], |r| r.get(0))?;
        Ok(told.filter(|told| !told.is_empty()).map(|told| serde_json::from_str(&told)).transpose()?)
    }
    /// The loose pictures that this file describes, if that's what it does and they're here.
    pub(super) fn described_by(&self, file: &Path) -> R<Option<i64>> {
        let Some(folder) = file.parent().filter(|_| about::beside(file)) else { return Ok(None) };
        self.db.one("select id from work where place = ?", [[bytes(folder), b"/"].concat()], |r| r.get(0))
    }
    /// What the folder a picture is in says about itself. It may have been read before the first picture was.
    pub(super) fn said_beside(&self, picture: &Path) -> Option<About> {
        let file = fs::symlink_metadata(picture.with_file_name("ComicInfo.xml")).ok()?;
        let small = file.is_file() && file.len() <= about::MOST as u64;
        small.then(|| fs::read(picture.with_file_name("ComicInfo.xml")).ok())?.map(|raw| about::read(&raw))
    }
    /// Writes down everything a work is called, in place of what it was called before.
    fn call(&self, work: i64, about: Option<&About>) -> R<()> {
        let sql = "select part, work.title, series.title, series.place = work.place or substr(series.place, -1) <> x'2f' from work join series on series.id = part where work.id = ?";
        let read = |r: &Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
        let Some((part, title, series, alone)): Option<(i64, String, String, bool)> = self.db.one(sql, [work], read)?
        else {
            return Ok(());
        };
        let mut names = about.map(|a| a.names.clone()).unwrap_or_default();
        let told = chapter::read(&title, (!alone).then_some(series.as_str()), about);
        self.told(work, &told)?;
        if told.number.is_some_and(|n| !title.contains(&chapter::shown(n))) {
            names.insert((Kind::Work, told.label));
        }
        if !alone {
            names.insert((Kind::Work, title));
        }
        names.insert((Kind::Series, series));
        let folded: BTreeSet<(Kind, String, String)> =
            names.into_iter().map(|(kind, name)| (kind, fold(&name), name)).filter(|(_, f, _)| !f.is_empty()).collect();
        let mut old: BTreeSet<i64> =
            self.db.all("select name from said where work = ?", [work], |r| r.get(0))?.into_iter().collect();
        for (kind, folded, shown) in folded {
            let find = "select id from name where part = ? and kind = ? and folded = ?";
            let known = self.db.one(find, params![part, kind as i64, folded], |r| r.get(0))?;
            let id: i64 = match known {
                Some(id) => id,
                None => {
                    // It may be a tag you took off.
                    if kind == Kind::Tag {
                        self.db.run("update series set stale = 1 where id = ?", [part])?;
                    }
                    self.name_it(part, kind, &shown, &folded)?
                }
            };
            old.remove(&id);
            self.db.run("insert into said values(?, ?) on conflict do nothing", [work, id])?;
        }
        for id in old {
            self.db.run("delete from said where work = ? and name = ?", [work, id])?;
        }
        Ok(())
    }

    pub(super) fn name_it(&self, part: i64, kind: Kind, shown: &str, folded: &str) -> R<i64> {
        let sql = "insert into name(part, kind, shown, folded) values(?, ?, ?, ?)";
        self.db.run(sql, params![part, kind as i64, shown, folded])?;
        let id = self.db.last_id();
        let all = letters::tokens(folded, latin(shown).as_deref());
        self.db.run("insert into piece(rowid, text) values(?, ?)", params![id, all])?;
        if !folded.is_ascii() {
            self.db.run("delete from to_spell where id = ?", [id])?;
        }
        Ok(id)
    }

    /// What else a series is called, who made it and what it's tagged with. The tags you added come first.
    pub(crate) fn called(&self, series: &Series) -> R<Vec<(Kind, String)>> {
        let sql = format!("{NAME} where part = ? and kind = ? and yours = ? limit 40");
        let one = |(kind, yours): (Kind, i64)| self.db.all(&sql, params![series.id, kind as i64, yours], Name::read);
        let all = [(Kind::Also, 0), (Kind::Person, 0), (Kind::Tag, 1), (Kind::Tag, 0)];
        let all = all.map(one).into_iter().collect::<R<Vec<_>>>()?;
        let by = self.choice(series, "byline")?;
        let original_byline = by.is_none();
        let original = all
            .into_iter()
            .flatten()
            .filter(|n| n.shown != series.title && (original_byline || n.kind != Kind::Person));
        Ok(original.map(|n| (n.kind, n.shown)).chain(by.map(|name| (Kind::Person, name))).collect())
    }
    /// The chapters of one series that fit these words, best first. "12" finds chapter 12 before chapter 120.
    pub(crate) fn works_called(&self, series: &[u8], words: &str, most: usize) -> R<Vec<Chapter>> {
        // Use the effective number after corrections. Keep punctuation in decimal
        // chapters and volumes instead of folding it into two independent words.
        let input = words.trim().to_ascii_lowercase();
        let volume = ["volume ", "vol. ", "vol ", "v"].iter().find_map(|p| input.strip_prefix(p));
        let digits = volume.or_else(|| input.strip_prefix("chapter ")).unwrap_or(&input).trim();
        if let Some(wanted) = chapter::written_number(digits) {
            let sql = "select chapter, volume, coalesce(renumber, number) from work
                where part = (select id from series where place = ?) order by spot";
            let field = if volume.is_some() { 1 } else { 2 };
            let rows =
                self.db.all(sql, [series], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<u32>>(field)?)))?;
            let mut unique = BTreeSet::new();
            let ids: Vec<_> = rows
                .into_iter()
                .filter(|(_, n)| *n == Some(wanted))
                .filter_map(|(id, _)| id)
                .filter(|id| unique.insert(*id))
                .take(most)
                .collect();
            if !ids.is_empty() {
                return self.chapters(series, ids);
            }
        }
        let (asked, sql) =
            (fold(words), format!("{NAME} where part = (select id from series where place = ?) and kind = ?"));
        let all = self.db.all(&sql, params![series, Kind::Work as i64], Name::read)?;
        let whole = |n: &Name| n.folded.split(' ').any(|w| w == asked);
        let mut all: Vec<_> = all
            .into_iter()
            .filter_map(|n| {
                Some((Reverse((whole(&n), fit(&asked, &n.folded).or_else(|| reading(&asked, &n.shown))?)), n))
            })
            .collect();
        all.sort_by(|(a, x), (b, y)| {
            a.cmp(b).then_with(|| (x.folded.len(), &x.folded).cmp(&(y.folded.len(), &y.folded)))
        });
        let (mut seen, mut out) = (BTreeSet::new(), vec![]);
        let sql = "select chapter, coalesce(retitle, name), coalesce(renumber, number) from work
            where part = (select id from series where place = ?) and chapter is not null
            and (retitle is not null or renumber is not null) order by spot";
        let read = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<u32>>(2)?));
        for (chapter, name, number) in self.db.all(sql, [series], read)? {
            let number = number.map(crate::chapter::shown).unwrap_or_default();
            let shown = format!("Chapter {number} {name}");
            if fit(&asked, &fold(&shown)).or_else(|| reading(&asked, &shown)).is_some() && seen.insert(chapter) {
                out.push(chapter);
            }
        }
        for (_, name) in all.into_iter().take(most) {
            let sql = "select chapter from said join work on work.id = said.work where said.name = ? and chapter is not null limit 20";
            out.extend(self.db.all(sql, [name.id], |r| r.get(0))?.into_iter().filter(|id: &i64| seen.insert(*id)));
        }
        out.truncate(most);
        self.chapters(series, out)
    }

    fn with(&self, pieces: &str, sees: Sees) -> R<Vec<i64>> {
        let only = match sees {
            Sees::You => String::new(),
            Sees::App { .. } => format!("and exists(select 1 from name where id = piece.rowid and {})", sees.names()),
        };
        let sql = format!("select rowid from piece where piece match ? {only} limit ?");
        self.db.all(&sql, params![pieces, FAR as i64], |r| r.get(0))
    }
    fn names(&self, ids: impl IntoIterator<Item = i64>) -> R<Vec<Name>> {
        let one = |id| self.db.one(&format!("{NAME} where id = ? and yours >= 0"), [id], Name::read);
        Ok(ids.into_iter().map(one).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
    }
    /// Names that fit what was typed. A name that begins with it is always among them, however many others there are.
    fn fitting(&self, asked: &str, sees: Sees) -> R<Vec<(Fit, Name)>> {
        let sql = format!("{NAME} where folded >= ? and folded < ? and {} order by folded limit ?", sees.names());
        let end = format!("{asked}\u{10ffff}");
        let begins = self.db.all(&sql, params![asked, end, FAR as i64], Name::read)?;
        let mut had: BTreeSet<i64> = begins.iter().map(|n| n.id).collect();
        let required = needed(asked).iter().map(|p| hex(p.as_bytes())).collect::<Vec<_>>();
        let all = required.join(" AND ");
        let rest = self.names(self.with(&all, sees)?.into_iter().filter(|id| !had.contains(id)))?;
        let mut hits: Vec<_> =
            begins.into_iter().chain(rest).filter_map(|n| Some((fit(asked, &n.folded)?, n))).collect();
        if eligible(asked) {
            let extra = required.iter().map(|token| format!("r{token}")).collect::<Vec<_>>().join(" AND ");
            had.extend(hits.iter().map(|(_, n)| n.id));
            for n in self.names(self.with(&extra, sees)?.into_iter().filter(|id| !had.contains(id)))? {
                if let Some(rank) = reading(asked, &n.shown) {
                    hits.push((rank, n));
                }
            }
        }
        Ok(hits)
    }
    /// The series with a name of one of these kinds that fits.
    pub(super) fn named(&self, asked: &str, kinds: &[Kind], sees: Sees) -> R<BTreeSet<i64>> {
        Ok(self
            .fitting(asked, sees)?
            .into_iter()
            .filter(|(_, n)| kinds.contains(&n.kind))
            .map(|(_, n)| n.part)
            .collect())
    }
    /// The closest names, for when something was misspelt. The rarest pieces say the most, so those are followed.
    fn guess(&self, asked: &str, sees: Sees) -> R<Vec<(Fit, Name)>> {
        let mut score: HashMap<i64, f64> = HashMap::new();
        for piece in pieces(asked).iter().take(200) {
            let token = hex(piece.as_bytes());
            let token = if eligible(asked) { format!("{token} OR r{token}") } else { token };
            let ids = self.with(&token, sees)?;
            for id in &ids {
                *score.entry(*id).or_default() += 1.0 / (ids.len() as f64).sqrt();
            }
        }
        let mut best: Vec<(i64, f64)> = score.into_iter().collect();
        best.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let names = self.names(best.into_iter().take(NEAR).map(|(id, _)| id))?;
        Ok(names.into_iter().filter_map(|n| Some((guess(asked, &n.folded, &n.shown)?, n))).collect())
    }
    /// The series that fit best, and whether that took a guess. Each one is listed once, for its best name.
    pub(crate) fn find(&self, words: &str, most: usize) -> R<(Vec<Hit>, bool)> {
        self.find_for(words, most, Sees::You)
    }
    /// The same, among what somebody may see.
    pub(crate) fn find_for(&self, words: &str, most: usize, sees: Sees) -> R<(Vec<Hit>, bool)> {
        let asked = query(words);
        if asked.is_empty() {
            return Ok((Vec::new(), false));
        }
        let mut all = self.fitting(&asked, sees)?;
        let guess = all.is_empty();
        if guess {
            all = self.guess(&asked, sees)?;
        }
        all.sort_by(|(a, x), (b, y)| {
            let rank = |fit: &Fit, n: &Name| (Reverse(*fit), n.kind, n.folded.len());
            rank(a, x).cmp(&rank(b, y)).then_with(|| (&x.folded, x.id).cmp(&(&y.folded, y.id)))
        });
        let mut seen = BTreeSet::new();
        let mut hits = Vec::new();
        for (_, name) in all.into_iter().filter(|(_, n)| seen.insert(n.part)).take(most) {
            let series = self.series_by(name.part)?;
            let sql = "select release from said join work on work.id = said.work where said.name = ? limit 1";
            let work = if name.kind == Kind::Work { self.db.one(sql, [name.id], |r| r.get(0))? } else { None };
            let work = work.flatten().map(|p| self.work_of(&Print::from_bytes(p))).transpose()?.flatten();
            let release = work.map(|work| self.latest(work)).transpose()?.and_then(|work| work.release);
            let series = series.map(|series| self.front(series)).transpose()?;
            hits.extend(series.map(|series| Hit { series, kind: name.kind, name: name.shown, release }));
        }
        Ok((hits, guess))
    }
}

#[cfg(test)]
mod tests;
