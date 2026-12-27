//! What you chose for a whole series is written on one of its chapters, and a chapter can be in more than one series. So one
//! choice can count for several, and each of them has to be on the list, and has to get its own back.
use super::{ELSEWHERE, Put, Shelf};
use crate::{
    R,
    answers::{hex, unhex},
    shelf::{
        Series, Work,
        shown::{Names, shown},
        yours::Way,
    },
};
use rusqlite::params;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What it's written on, what was chosen, and when.
pub(super) type Choice = (Vec<u8>, String, i64);

pub(super) fn json(all: &[Choice]) -> Value {
    all.iter().map(|(about, value, at)| json!([hex(about), value, at])).collect()
}
pub(super) fn read(all: &Value) -> Option<Vec<Choice>> {
    let one = |v: &Value| Some((unhex(v[0].as_str()?)?, v[1].as_str()?.into(), v[2].as_i64()?));
    all.as_array()?.iter().map(one).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Written {
    rows: Vec<Vec<Choice>>,
    // Older lists kept only the sorted rows.
    folders: Vec<Vec<u8>>,
}
impl Written {
    pub(super) fn add_to(&self, put: &mut Value) {
        put["then"] = self.rows.iter().map(|row| json(row)).collect();
        if !self.folders.is_empty() {
            put["folders"] = self.folders.iter().map(|place| Value::from(hex(place))).collect();
        }
    }
    pub(super) fn read(v: &Value) -> Option<Self> {
        let rows: Vec<_> = v["then"].as_array()?.iter().map(read).collect::<Option<_>>()?;
        let Some(folders) = v.get("folders") else { return Some(Self { rows, folders: vec![] }) };
        let folders: Vec<_> = folders.as_array()?.iter().map(|place| unhex(place.as_str()?)).collect::<Option<_>>()?;
        (folders.len() == rows.len()).then_some(Self { rows, folders })
    }
}

impl Shelf {
    /// Every series with one of these chapters in it: its number here, and where it is.
    fn holding_choices<'a>(&self, abouts: impl Iterator<Item = &'a Vec<u8>>) -> R<BTreeSet<(i64, Vec<u8>)>> {
        let mut all = BTreeSet::new();
        for about in abouts {
            let sql =
                "select distinct series.id, series.place from work join series on series.id = part where same = ?";
            all.extend(self.db.all(sql, [about], |r| Ok((r.get(0)?, r.get(1)?)))?);
        }
        Ok(all)
    }
    /// Every choice written on a chapter of this series, in the order they were made. The last one counts.
    fn written(&self, series: i64, what: &str, back: &[Choice]) -> R<Vec<Choice>> {
        let sql = "select distinct about, value, at from work join yours.fact on about = same and what = ?
            and yours.fact.spot = 0 where part = ?";
        let mut all: Vec<Choice> =
            self.db.all(sql, params![what, series], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        // A choice can survive its first chapter under the series name. Replay it only if it actually won.
        // Keep checking any such choice in the undo list, even after the script has superseded it.
        let sql = "select about, value, at from yours.fact where about = ? and what = ? and spot = 0";
        let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
        if let Some(title) = self.unique_title(series)?
            && let Some(name) = self.db.one(sql, params![title, what], read)?
            && (back.iter().any(|c| c.0 == title) || all.iter().all(|c| (c.2, &c.1) < (name.2, &name.1)))
        {
            all.push(name);
        }
        all.sort_by(|a, b| (a.2, &a.1, &a.0).cmp(&(b.2, &b.1, &b.0)));
        Ok(all)
    }
    /// Every series this is a choice for, and what each one has now.
    pub(super) fn over(&self, put: &Put) -> R<Vec<(Vec<u8>, String)>> {
        if !put.series() {
            return Ok(vec![]);
        }
        let of = |(id, place)| Ok((place, self.choice_at(id, &put.what)?.unwrap_or_default()));
        self.holding_choices([&put.about].into_iter())?.into_iter().map(of).collect()
    }
    /// What has to be said again, in the order it was said, for every series to be as it is now. Saying one again can count
    /// for more series than the script changed, so theirs are said again after it.
    pub(super) fn to_say_again(&self, put: &Put) -> R<Vec<Choice>> {
        let first = put.was.clone().unwrap_or((String::new(), -1));
        let mut all = BTreeMap::from([(put.about.clone(), first)]);
        loop {
            let known = all.len();
            for (id, _) in self.holding_choices(all.clone().keys())? {
                all.extend(self.written(id, &put.what, &[])?.pop().map(|(about, value, at)| (about, (value, at))));
            }
            if all.len() == known {
                return Ok(all.into_iter().map(|(about, (value, at))| (about, value, at)).collect());
            }
        }
    }
    /// Every series that would change if this was put back.
    pub(super) fn reaches(&self, put: &Put) -> R<BTreeSet<(i64, Vec<u8>)>> {
        self.holding_choices(put.back.iter().map(|(about, ..)| about).chain([&put.about]))
    }
    /// Keep the old sort order for stored lists, but remember which folder each row belongs to.
    pub(super) fn all_written(&self, put: &Put) -> R<Written> {
        let mut all = vec![];
        for (id, place) in self.reaches(put)? {
            all.push((self.written(id, &put.what, &put.back)?, place));
        }
        all.sort();
        let (rows, folders) = all.into_iter().unzip();
        Ok(Written { rows, folders })
    }
    pub(super) fn choices_changed(&self, put: &Put) -> R<bool> {
        let now = self.all_written(put)?;
        if now.rows != put.then.rows {
            return Ok(true);
        }
        if now.folders == put.then.folders || put.then.folders.is_empty() {
            return Ok(false);
        }
        // A rename can take its row with it. Folders still here must each have their own row.
        let here: BTreeMap<_, _> = now.folders.iter().zip(&now.rows).collect();
        for (place, row) in put.then.folders.iter().zip(&put.then.rows) {
            match here.get(place) {
                Some(current) if *current != row => return Ok(true),
                None if self.series_at(place)?.is_some() => return Ok(true),
                _ => {}
            }
        }
        Ok(false)
    }
    /// Whether there's a choice as new as the ones undo would write, on this shelf or not. If a clock is ahead, one you
    /// made since has a time that's only just later than the script's, and undo could get the last word over it.
    pub(super) fn chose_right_after(&self, what: &str, all: &[Put]) -> R<bool> {
        let last = all.iter().map(|p| p.at).max().unwrap_or_default();
        let most = all.iter().map(|p| 1 + p.back.len()).sum::<usize>();
        let sql = "select 1 from yours.fact where at > ? and at <= ? and what = ? limit 1";
        Ok(self.db.one(sql, params![last, last + 1 + most as i64, what], |_| Ok(()))?.is_some())
    }
    /// The series that stay when these chapters go, but whose choice is written on one of them, or will be.
    pub(crate) fn lose_a_choice(&self, gone: &[Work], puts: &[Put]) -> R<Vec<Series>> {
        let gone: BTreeSet<Vec<u8>> = gone.iter().filter_map(Work::same).map(|same| same.as_bytes().to_vec()).collect();
        let mut all = vec![];
        for (id, place) in self.holding_choices(gone.iter())? {
            let sql = "select same from work where part = ? and same is not null";
            let mut left = self.db.all(sql, [id], |r| r.get::<_, Vec<u8>>(0))?;
            left.retain(|same| !gone.contains(same));
            let mut lost = puts.iter().any(|p| p.series() && gone.contains(&p.about));
            for what in ["way", "maker"] {
                lost |= self.written(id, what, &[])?.pop().is_some_and(|(about, ..)| gone.contains(&about));
            }
            if lost && !left.is_empty() {
                all.extend(self.series_at(&place)?);
            }
        }
        Ok(all)
    }
    /// A line for every series that ends up with another choice.
    pub(super) fn chooses(&self, put: &Put, all: &[Put], names: &Names) -> R<Vec<String>> {
        let mut lines = vec![];
        for (place, was) in put.over.iter().filter(|(_, was)| *was != put.value) {
            // Something later in the list can choose for the same series, and then only that counts.
            let later = |p: &Put| p.what == put.what && p.at > put.at && p.over.iter().any(|(at, _)| at == place);
            if all.iter().any(later) {
                continue;
            }
            let name = self.series_at(place)?.map_or_else(|| ELSEWHERE.into(), |series| names.series(&series));
            lines.push(match put.what.as_str() {
                "way" => format!("{name}: reads {} → {}", way(was), way(&put.value)),
                _ => format!("{name}: stays with {} → {}", who(was), who(&put.value)),
            });
        }
        Ok(lines)
    }
}
fn way(text: &str) -> String {
    match text {
        "" => "auto".into(),
        text => Way::read(text).map_or_else(|| shown(text), |way| way.name().into()),
    }
}
fn who(text: &str) -> String {
    if text.is_empty() { "nobody".into() } else { shown(text) }
}
