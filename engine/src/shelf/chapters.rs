//! Chapters, and the editions of each one.
use super::{
    Shelf,
    rows::{Series, Work},
    yours::Way,
};
use crate::order;
use crate::{
    R,
    about::Kind,
    chapter::{Told, gap},
};
use rusqlite::{Row, params};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

/// One chapter, and every edition of it: who made it, in which language, and which try.
pub(crate) struct Chapter {
    pub(crate) spot: Vec<u8>,
    /// How many chapters aren't here, just before this one.
    pub(crate) missing: u32,
    /// You've finished one of them.
    pub(crate) done: bool,
    /// The one to open.
    pub(crate) work: Work,
    /// The rest, in reading order.
    pub(crate) others: Vec<Work>,
}
/// The chapter before, and the one after with how many are missing on the way to it.
pub(crate) type Beside = (Option<Work>, Option<(Work, u32)>);
/// What you'd rather read when there's a choice.
struct Taste {
    /// Who you said to stay with.
    chosen: Option<String>,
    /// Who made the last one you opened, and its language.
    maker: String,
    lang: String,
}
impl Taste {
    /// Never a version that its publisher fixed. Then one you're in the middle of comes first, then who you chose, then whatever is most like the last one you opened, then one that nobody changed.
    fn pick(&self, mut all: Vec<Work>) -> Option<(Work, Vec<Work>)> {
        let score = |w: &Work| {
            (
                w.fix.opens.is_none(),
                w.seen.filter(|_| !w.at.done),
                self.chosen.as_ref() == Some(&w.maker),
                w.lang == self.lang,
                w.maker == self.maker,
                w.seen,
                w.was.is_empty(),
                w.revision,
            )
        };
        let best = (0..all.len()).max_by_key(|i| (all.get(*i).map(score), Reverse(*i)))?;
        Some((all.remove(best), all))
    }
}

impl Shelf {
    /// Which way a whole series goes, as far as anything in it says. One chapter often says nothing, and a story that turned
    /// the other way half way through would be wrong. Something in Japanese goes right to left, and so does its translation.
    ///
    /// The shape of its pages comes from its first few chapters, so a long series is as quick as a short one.
    pub(crate) fn leans(&self, series: &Series) -> R<Option<Way>> {
        let yes =
            |sql: &str| -> R<bool> { Ok(self.db.one(sql, [series.id], |r| r.get(0))?.flatten().unwrap_or(false)) };
        let tag = Kind::Tag as i64;
        if yes(&format!(
            "select exists(select 1 from name where part = ? and kind = {tag} and yours >= 0 and folded in ('long strip', 'webtoon', 'webtoons'))"
        ))? || yes(
            "select sum(tall >= wide * 2) * 2 > count(*) from page where file in (select id from file where work in (select id from work where part = ? order by spot limit 8))",
        )? {
            return Ok(Some(Way::Down));
        }
        Ok(yes("select exists(select 1 from work where part = ? and (leftward or lang = 'ja'))")?.then_some(Way::Rtl))
    }
    /// Writes down what a work's name says.
    pub(super) fn told(&self, work: i64, told: &Told) -> R<()> {
        let sql = "update work set front = ?, solely = ?, volume = ?, number = ?, revision = ?, maker = ?, lang = ?, label = ?, name = ? where id = ?";
        let Told { front, only, volume, number, revision, maker, lang, label, name } = told;
        self.db.run(sql, params![front, only, volume, number, revision, maker, lang, label, name, work]).map(drop)
    }
    /// Puts every series that changed back in order.
    pub(crate) fn settle(&self) -> R<()> {
        self.dress()?;
        for (id, spot) in
            self.db.all("select id, spot from series where stale = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?
        {
            let missing = self.order(id, spot)?;
            self.bring(id)?;
            self.chosen(id)?;
            self.db.run("update series set stale = 0, checked = 0, missing = ? where id = ?", params![missing, id])?;
        }
        self.veil()
    }
    fn order(&self, series: i64, start: Vec<u8>) -> R<i64> {
        let sql =
            "select front, solely, volume, number, id, place, spot, chapter from work where part = ? order by spot";
        type Was = (i64, Vec<u8>, Vec<u8>, Option<i64>);
        let read = |r: &Row| {
            let told =
                Told { front: r.get(0)?, only: r.get(1)?, volume: r.get(2)?, number: r.get(3)?, ..Told::default() };
            Ok((told, (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))
        };
        let (mut told, works): (Vec<_>, Vec<Was>) = self.db.all(sql, [series], read)?.into_iter().unzip();
        let sql = "select spot, id, missing from chapter where part = ? order by spot";
        let mut old: BTreeMap<Vec<u8>, (i64, u32)> =
            self.db.all(sql, [series], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.into_iter().collect();
        let mut kept = BTreeSet::new();
        let mut skipped = 0;
        let ids = works.iter().map(|w| w.0).collect::<Vec<_>>();
        for (slot, (work, place, was, chapter)) in self.corrected(series, &mut told, &ids)?.into_iter().zip(works) {
            let spot = [&start[..], &slot.key].concat();
            let id = match old.get(&spot).copied() {
                Some((id, missing)) => {
                    if missing != slot.missing {
                        self.db.run("update chapter set missing = ? where id = ?", params![slot.missing, id])?;
                        old.insert(spot.clone(), (id, slot.missing));
                    }
                    id
                }
                None => {
                    let sql = "insert into chapter(part, spot, missing) values(?, ?, ?)";
                    self.db.run(sql, params![series, spot, slot.missing])?;
                    let id = self.db.last_id();
                    old.insert(spot.clone(), (id, slot.missing));
                    id
                }
            };
            if kept.insert(id) {
                skipped += i64::from(slot.missing);
            }
            let spot = [spot, order::key(&String::from_utf8_lossy(&place))].concat();
            if chapter != Some(id) || was != spot {
                self.db.run("update work set chapter = ?, spot = ? where id = ?", params![id, spot, work])?;
            }
        }
        for (id, _) in old.values().filter(|(id, _)| !kept.contains(id)) {
            self.db.run("delete from chapter where id = ?", [id])?;
        }
        Ok(skipped)
    }

    /// Nobody has to choose a language. It's the one you read last in this series, or else anywhere on the shelf.
    fn taste(&self, series: i64, chosen: Option<String>) -> R<Taste> {
        let sql = "select maker, lang from work where part = ? and seen > 0 order by seen desc limit 1";
        if let Some((maker, lang)) = self.db.one(sql, [series], |r| Ok((r.get(0)?, r.get(1)?)))? {
            return Ok(Taste { chosen, maker, lang });
        }
        let sql = "select lang from work where seen > 0 and lang <> '' order by seen desc limit 1";
        let lang = self.db.one(sql, [], |r| r.get(0))?.unwrap_or_default();
        Ok(Taste { chosen, maker: String::new(), lang })
    }
    /// Every edition of the chapter this is. Two files with the same pages are one edition.
    pub(crate) fn editions(&self, work: &Work) -> R<Vec<Work>> {
        self.all_of(work.chapter.unwrap_or(-1), Some(work))
    }
    fn all_of(&self, chapter: i64, keep: Option<&Work>) -> R<Vec<Work>> {
        let mut all = self.known_in(chapter, keep.map(|w| w.id))?;
        let mut seen: BTreeSet<_> = keep.iter().filter_map(|w| w.same.clone()).collect();
        let mine = |w: &Work| keep.is_some_and(|k| k.id == w.id);
        // If only its name was fixed, it's the one with the new name.
        let first = |w: &Work, seen: &mut BTreeSet<_>| w.same.clone().is_none_or(|s| seen.insert(s));
        let opens = |w: &Work| w.fix.opens.is_none();
        let kept: BTreeSet<i64> = [true, false]
            .into_iter()
            .flat_map(|best| all.iter().filter(move |w| opens(w) == best))
            .filter(|w| mine(w) || first(w, &mut seen))
            .map(|w| w.id)
            .collect();
        // It stands where the first of them would, so giving a file another name never changes which edition opens.
        let first: Vec<_> = all.iter().map(|w| w.same.clone().ok_or(w.id)).collect();
        let stands: BTreeMap<i64, _> =
            all.iter().zip(&first).map(|(w, same)| (w.id, first.iter().position(|s| s == same))).collect();
        all.retain(|w| kept.contains(&w.id));
        all.sort_by_key(|w| stands.get(&w.id).copied());
        Ok(all)
    }
    pub(super) fn chapters(&self, series: &[u8], ids: Vec<i64>) -> R<Vec<Chapter>> {
        let Some(series) = self.series_at(series)? else { return Ok(vec![]) };
        let taste = self.taste(series.id, self.maker(&series)?)?;
        let sql = "select spot, missing, done from chapter where id = ?";
        let mut out = vec![];
        for id in ids {
            let row = self.db.one(sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            if let (Some((spot, missing, done)), Some((work, others))) = (row, taste.pick(self.all_of(id, None)?)) {
                out.push(Chapter { spot, missing, done, work, others });
            }
        }
        Ok(out)
    }
    /// One screen of the chapters in a series, after the one at `spot`.
    pub(crate) fn chapters_in(&self, series: &[u8], spot: &[u8], most: usize) -> R<Vec<Chapter>> {
        let sql = "select id from chapter where part = (select id from series where place = ?) and spot > ? order by spot limit ?";
        self.chapters(series, self.db.all(sql, params![series, spot, most as i64], |r| r.get(0))?)
    }

    /// The chapters before and after this one, in an edition to go on with, and how many are missing on the way to the
    /// next. It never changes language by itself. If nobody said what language something is in, it's worth a look.
    pub(crate) fn beside(&self, work: &Work) -> R<Beside> {
        let sql =
            "select work.part, chapter.spot from work join chapter on chapter.id = work.chapter where work.id = ?";
        let Some((part, spot)): Option<(i64, Vec<u8>)> = self.db.one(sql, [work.id], |r| Ok((r.get(0)?, r.get(1)?)))?
        else {
            return Ok((None, None));
        };
        let chosen = self.series_of(work.id)?.map(|s| self.maker(&s)).transpose()?.flatten();
        let taste = Taste { chosen, maker: work.maker.clone(), lang: work.lang.clone() };
        let fits = |lang: &str| lang.is_empty() || work.lang.is_empty() || *lang == work.lang;
        let to = |from: &[u8], sign, way| -> R<Option<Work>> {
            let near = |lang: Option<&str>| {
                let only = if lang.is_some() { "and lang = ?3" } else { "and ?3 is null" };
                let sql = format!(
                    "select spot, chapter from work where part = ?1 and spot {sign} ?2 {only} order by spot {way} limit 1"
                );
                self.db.one(&sql, params![part, from, lang], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?)))
            };
            let found = if work.lang.is_empty() {
                near(None)?
            } else {
                let both = near(Some(&work.lang))?.into_iter().chain(near(Some(""))?);
                if sign == "<" { both.max() } else { both.min() }
            };
            let Some((_, chapter)) = found else { return Ok(None) };
            let all = self.all_of(chapter, None)?.into_iter().filter(|w| fits(&w.lang)).collect();
            Ok(taste.pick(all).map(|(work, _)| work))
        };
        // Every edition of this chapter sorts between these two.
        let after = to(&[&spot[..], &[u8::MAX]].concat(), ">", "asc")?;
        let missing = |next: &Work| gap((&work.front, work.number), (&next.front, next.number));
        Ok((to(&spot, "<", "desc")?, after.map(|next| (missing(&next), next)).map(|(n, next)| (next, n))))
    }

    /// Everybody who made something in a series.
    pub(crate) fn makers(&self, series: &Series) -> R<Vec<String>> {
        let (mut out, mut last) = (vec![], String::new());
        while out.len() < 50 {
            let sql = "select maker from work where part = ? and maker > ? order by maker limit 1";
            let Some(maker) = self.db.one(sql, params![series.id, last], |r| r.get::<_, String>(0))? else { break };
            last.clone_from(&maker);
            out.push(maker);
        }
        Ok(out)
    }
    /// Who you chose to stay with, if you did.
    pub(crate) fn maker(&self, series: &Series) -> R<Option<String>> {
        self.choice(series, "maker")
    }
    pub(crate) fn stay(&self, series: &Series, maker: Option<&str>) -> R<()> {
        self.choose(series, "maker", 0, maker.unwrap_or(""))
    }
}

#[cfg(test)]
mod tests;
