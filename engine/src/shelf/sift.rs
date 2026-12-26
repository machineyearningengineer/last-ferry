//! Part of the shelf, in the order you want it. Every one of these has an index of its own, so a screen of the comics you
//! haven't started is as quick on a big shelf as the first screen of all of them.
use super::{
    Shelf,
    rows::{SERIES, Series},
};
use crate::R;
use rusqlite::{Row, params_from_iter, types::Value};

/// How far you are in a series.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stage {
    New,
    Reading,
    Read,
}
impl Stage {
    pub(crate) const ALL: [Stage; 3] = [Stage::New, Stage::Reading, Stage::Read];
    pub(crate) fn name(self) -> &'static str {
        ["new", "reading", "read"][self as usize]
    }
}
/// What comes first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Sort {
    #[default]
    Name,
    /// The last one you opened.
    Opened,
    /// The last one something came for.
    Added,
}
impl Sort {
    pub(crate) const ALL: [Sort; 3] = [Sort::Name, Sort::Opened, Sort::Added];
    pub(crate) fn name(self) -> &'static str {
        ["name", "opened", "added"][self as usize]
    }
}
/// Which series, and in what order. Nothing chosen is all of them, by name.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Sift {
    pub(crate) stage: Option<Stage>,
    /// Only the ones that are all here.
    pub(crate) saved: bool,
    pub(crate) sort: Sort,
}

/// Where a screen ends: how far down the order, and which series that was.
fn mark(r: &Row, sort: Sort) -> rusqlite::Result<Vec<u8>> {
    if sort == Sort::Name {
        return r.get(1);
    }
    let [id, when] = [r.get::<_, i64>(0)?, r.get::<_, i64>(1)?];
    Ok([when.to_be_bytes(), id.to_be_bytes()].concat())
}

impl Shelf {
    /// One screen, after wherever an earlier one ended, and where this one does.
    pub(crate) fn sifted(&self, sift: Sift, after: &[u8], most: usize) -> R<(Vec<Series>, Option<Vec<u8>>)> {
        let (mut sql, mut with) = (vec![], vec![]);
        let (by, order) = match sift.sort {
            Sort::Name => ("spot", "spot"),
            Sort::Opened => ("seen", "seen desc, id desc"),
            Sort::Added => ("came", "came desc, id desc"),
        };
        if sift.sort == Sort::Name {
            sql.push("spot > ?".into());
            with.push(Value::Blob(after.into()));
        } else {
            let (when, id) = match after.as_chunks::<8>() {
                ([], []) => (i64::MAX, i64::MAX),
                ([when, id], []) => (i64::from_be_bytes(*when), i64::from_be_bytes(*id)),
                _ => return Err("`after` isn't from an earlier answer".into()),
            };
            sql.push(format!("({by}, id) < (?, ?)"));
            with.extend([Value::Integer(when), Value::Integer(id)]);
        }
        if let Some(stage) = sift.stage {
            sql.push("stage = ?".into());
            with.push(Value::Integer(stage as i64));
        }
        if sift.saved {
            sql.push("lacks = 0".into());
        }
        with.push(Value::Integer(i64::try_from(most)?));
        let sql = format!("select id, {by} from series where {} order by {order} limit ?", sql.join(" and "));
        let rows = self.db.all(&sql, params_from_iter(with), |r| Ok((r.get::<_, i64>(0)?, mark(r, sift.sort)?)))?;
        let end = rows.last().filter(|_| rows.len() == most).map(|(_, mark)| mark.clone());
        let sql = format!("{SERIES} where id = ?");
        let one = |(id, _): &(i64, _)| self.db.one(&sql, [id], Series::read);
        let all = rows.iter().map(one).collect::<R<Vec<_>>>()?;
        Ok((all.into_iter().flatten().map(|series| self.front(series)).collect::<R<_>>()?, end))
    }
    /// How many series are at each stage, and how many of all of them aren't all here.
    pub(crate) fn staged(&self) -> R<([u64; 3], u64)> {
        let count = |only: String| -> R<u64> {
            let sql = format!("select count(*) from series where {only}");
            Ok(self.db.one(&sql, [], |r| r.get::<_, i64>(0))?.unwrap_or_default().unsigned_abs())
        };
        let [new, reading, read] = Stage::ALL.map(|stage| count(format!("stage = {}", stage as i64)));
        Ok(([new?, reading?, read?], count("lacks = 1".into())?))
    }
}

#[cfg(test)]
pub(crate) mod tests;
