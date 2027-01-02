//! Part of the shelf, in the order you want it. Every one of these has an index of its own, so a screen of the comics you
//! haven't started is as quick on a big shelf as the first screen of all of them.
use super::{
    Shelf,
    filter::{Asks, Seen},
    rows::{SERIES, Series},
    shown_to::Sees,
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
    /// Its column, and the order by it.
    fn sql(self) -> (&'static str, &'static str) {
        match self {
            Sort::Name => ("spot", "spot"),
            Sort::Opened => ("seen", "seen desc, id desc"),
            Sort::Added => ("came", "came desc, id desc"),
        }
    }
}
/// How many rows are looked at in one go.
const STEP: usize = 500;
/// Where a series is in the order, and what a filter asks of it.
type Line = (Vec<u8>, Seen);

/// Which series, and in what order. Nothing chosen is all of them, by name.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Sift {
    pub(crate) stage: Option<Stage>,
    /// Only the ones that are all here.
    pub(crate) saved: bool,
    pub(crate) sort: Sort,
    pub(crate) asks: Asks,
    pub(crate) sees: Sees,
}

/// Where a screen ends: how far down the order, and which series that was.
fn mark(r: &Row, sort: Sort) -> rusqlite::Result<Vec<u8>> {
    if sort == Sort::Name {
        return r.get(1);
    }
    let [id, when] = [r.get::<_, i64>(0)?, r.get::<_, i64>(1)?];
    Ok([when.to_be_bytes(), id.to_be_bytes()].concat())
}
fn line(r: &Row, sort: Sort) -> rusqlite::Result<Line> {
    Ok((mark(r, sort)?, Seen::read(r, r.get(0)?, 2)?))
}

impl Shelf {
    /// One screen, after wherever an earlier one ended, and where this one does.
    pub(crate) fn sifted(&self, sift: &Sift, after: &[u8], most: usize) -> R<(Vec<Series>, Option<Vec<u8>>)> {
        let rows = if sift.asks.is_empty() { self.rows(sift, after, most)? } else { self.picked(sift, after, most)? };
        let end = rows.last().filter(|_| rows.len() == most).map(|(mark, _)| mark.clone());
        let sql = format!("{SERIES} where id = ?");
        let one = |(_, seen): &Line| self.db.one(&sql, [seen.id], Series::read);
        let all = rows.iter().map(one).collect::<R<Vec<_>>>()?;
        Ok((all.into_iter().flatten().map(|series| self.front(series)).collect::<R<_>>()?, end))
    }
    fn rows(&self, sift: &Sift, after: &[u8], most: usize) -> R<Vec<Line>> {
        let (mut sql, mut with) = (vec![], vec![]);
        let (by, order) = sift.sort.sql();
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
        let columns = Seen::COLUMNS;
        let sql =
            format!("select id, {by}, {columns} from series where {} order by {order} limit ?", sql.join(" and "));
        self.db.all(&sql, params_from_iter(with), |r| line(r, sift.sort))
    }
    /// The ones that fit what was asked. If a filter names the series it could be, only those are looked at. Otherwise it goes
    /// down the shelf until there are enough.
    fn picked(&self, sift: &Sift, after: &[u8], most: usize) -> R<Vec<Line>> {
        let (tests, mut out) = (self.tests(&sift.asks, sift.sees)?, vec![]);
        if let Some(only) = tests.only().filter(|only| only.len() <= STEP) {
            let sql = format!("select id, {}, {} from series where id = ?", sift.sort.sql().0, Seen::COLUMNS);
            let past = |mark: &Vec<u8>| {
                after.is_empty() || if sift.sort == Sort::Name { &mark[..] > after } else { &mark[..] < after }
            };
            let fits = |one: &Seen| sift.stage.is_none_or(|stage| one.at(stage)) && !(sift.saved && one.lacks);
            for id in only {
                let one = self.db.one(&sql, [id], |r| line(r, sift.sort))?;
                out.extend(one.filter(|(mark, one)| past(mark) && fits(one) && tests.pass(one)));
            }
            out.sort_by(|(a, _), (b, _)| if sift.sort == Sort::Name { a.cmp(b) } else { b.cmp(a) });
            out.truncate(most);
            return Ok(out);
        }
        let mut after = after.to_vec();
        loop {
            let some = self.rows(sift, &after, STEP)?;
            let more = some.len() == STEP;
            if let Some((mark, _)) = some.last() {
                after.clone_from(mark);
            }
            out.extend(some.into_iter().filter(|(_, one)| tests.pass(one)));
            if out.len() >= most || !more {
                out.truncate(most);
                return Ok(out);
            }
        }
    }
    /// How many series fit.
    pub(crate) fn how_many(&self, asks: &Asks) -> R<usize> {
        let sift = Sift { asks: asks.clone(), ..Sift::default() };
        Ok(if sift.asks.is_empty() { 0 } else { self.picked(&sift, &[], usize::MAX)?.len() })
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
    /// How many you're reading have a new chapter since you last opened them.
    pub(crate) fn gained(&self) -> R<u64> {
        let sql = format!("select count(*) from series where {}", Seen::GAINED);
        Ok(self.db.one(&sql, [], |r| r.get::<_, i64>(0))?.unwrap_or_default().unsigned_abs())
    }
}

#[cfg(test)]
pub(crate) mod tests;
