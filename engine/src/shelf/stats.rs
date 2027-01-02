//! How long you read for, once you've asked Ferry to count. It's kept on this device: these rows are never facts, so they're
//! never synced, exported, carried in a folder or answered to a guest or an agent. Only the app's own screens can ask.
//!
//! A day or an hour is the local one when it was counted. Nothing is ever filled in for a time that wasn't.
use super::{Shelf, Work};
use crate::R;
use ferry_core::Print;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

/// `series` is which one it was when it was counted, for a chapter that's gone since.
/// `counting` holds each stretch from turning it on to turning it off. One with no end is still going.
pub(super) const TABLES: &str = "create table if not exists yours.spent(shelf text not null, day text not null,
    hour integer not null check(hour between 0 and 23), about blob not null, seconds integer not null, finished integer not null,
    series text not null, primary key(shelf, day, hour, about)) without rowid;
    create table if not exists yours.counting(shelf text not null, spot integer not null, began text not null, ended text,
    primary key(shelf, spot)) without rowid;";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    /// This `month`, this `year`, or `all` of it.
    Look {
        day: String,
        over: String,
    },
    On {
        day: String,
    },
    Off {
        day: String,
    },
    /// Time with a page in front of you, which the app has measured.
    Add {
        release: String,
        day: String,
        hour: u8,
        seconds: u32,
        done: bool,
    },
    /// One series, by the id `look` gave it, or everything.
    Forget {
        day: String,
        series: Option<String>,
    },
    Save {
        day: String,
        file: PathBuf,
    },
}

/// Chapters read from a server have no pages of ours to know them by, so they're counted together.
const SERVERS: &str = "servers";
/// Counted once, and nothing of its series is on the shelf now.
const GONE: &str = "gone";
/// What every series on the shelf is called, by the id it's counted under.
type Names = BTreeMap<String, String>;

struct Row {
    day: String,
    hour: usize,
    about: Vec<u8>,
    series: String,
    seconds: u64,
    finished: bool,
}
#[derive(Default)]
struct Part {
    title: String,
    seconds: u64,
    finished: BTreeSet<(String, Vec<u8>)>,
}
/// Some days, added up.
#[derive(Default)]
struct Sum {
    seconds: u64,
    days: BTreeSet<String>,
    hours: [u64; 24],
    parts: BTreeMap<String, Part>,
}
impl Sum {
    fn finished(&self) -> usize {
        self.parts.values().map(|p| p.finished.len()).sum()
    }
    /// The longest first.
    fn parts(&self) -> Vec<(&String, &Part)> {
        let mut all: Vec<_> = self.parts.iter().collect();
        all.sort_by(|(_, a), (_, b)| b.seconds.cmp(&a.seconds).then_with(|| a.title.cmp(&b.title)));
        all
    }
}

impl Shelf {
    pub(crate) fn stats(&self, raw: &str) -> R<Value> {
        if raw.len() > 4096 {
            return Err("Stats request too large".into());
        }
        let request: Request = serde_json::from_str(raw).map_err(|_| "Invalid stats request")?;
        match request {
            Request::Look { day, over } => {
                let day = self.day(&day)?;
                let from = match over.as_str() {
                    "month" => Some(format!("{}-01", &day[..7])),
                    "year" => Some(format!("{}-01-01", &day[..4])),
                    "all" => None,
                    _ => return Err("Invalid stats request".into()),
                };
                self.added_up(from.as_deref(), &day)
            }
            Request::On { day } => {
                let day = self.day(&day)?;
                let change = self.begin()?;
                if !self.counting()? {
                    self.start(&day)?;
                }
                change.finish()?;
                Ok(json!(true))
            }
            Request::Off { day } => {
                let sql = "update yours.counting set ended = max(began, ?) where shelf = ? and ended is null";
                self.db.run(sql, params![self.day(&day)?, self.folder()])?;
                Ok(json!(false))
            }
            Request::Add { release, day, hour, seconds, done } => {
                self.spend(&release, &self.day(&day)?, hour, seconds, done).map(Value::Bool)
            }
            Request::Forget { day, series } => {
                let day = self.day(&day)?;
                let change = self.begin()?;
                match series {
                    Some(series) => self.forget_part(&series)?,
                    None => self.forget_every_shelf(&day)?,
                }
                change.finish()?;
                self.db.settle();
                Ok(json!(true))
            }
            Request::Save { day, file } => {
                std::fs::write(file, self.written_out(&self.day(&day)?)?)?;
                Ok(json!(true))
            }
        }
    }

    /// A real date, written the one way that also sorts.
    fn day(&self, day: &str) -> R<String> {
        let real = self.db.one("select date(?1) is ?1 and length(?1) = 10", [day], |r| r.get::<_, bool>(0))?;
        if real != Some(true) {
            return Err("Invalid day".into());
        }
        Ok(day.into())
    }
    fn counting(&self) -> R<bool> {
        let sql = "select 1 from yours.counting where shelf = ? and ended is null limit 1";
        Ok(self.db.one(sql, [self.folder()], |_| Ok(()))?.is_some())
    }
    fn start(&self, day: &str) -> R<()> {
        let sql = "insert into yours.counting(shelf, spot, began)
            select ?1, coalesce(max(spot), 0) + 1, ?2 from yours.counting where shelf = ?1";
        self.db.run(sql, params![self.folder(), day]).map(drop)
    }

    /// Nothing is written unless you've turned it on, and nothing for a day before that. Says whether it was. The day before
    /// is fine, because that's where you are again after flying west over the date line.
    fn spend(&self, release: &str, day: &str, hour: u8, seconds: u32, done: bool) -> R<bool> {
        // The app writes one hour at a time.
        if hour > 23 || seconds > 3600 || (seconds == 0 && !done) {
            return Err("Invalid time".into());
        }
        let about = if release.starts_with("online.") {
            SERVERS.as_bytes().to_vec()
        } else {
            let release = Print::read(release).ok_or("Invalid release")?;
            match self.work_of(&release)?.and_then(|w| w.same) {
                Some(same) => same,
                None => return Ok(false),
            }
        };
        // Looking at the last page on both sides of midnight is finishing it once. Chapters from servers share one row, so
        // there's no telling whether it's the same one.
        let sql = "select 1 from yours.spent where shelf = ?1 and day in (date(?2, '-1 day'), date(?2, '+1 day'))
            and hour between 0 and 23 and about = ?3 and finished limit 1";
        let twice = done
            && about != SERVERS.as_bytes()
            && self.db.one(sql, params![self.folder(), day, about], |_| Ok(()))?.is_some();
        let done = done && !twice;
        if seconds == 0 && !done {
            return self.counting();
        }
        let series = self.part_of(&about, "", &Names::new())?.0;
        let sql = "insert into yours.spent select ?1, ?2, ?3, ?4, ?5, ?6, ?7
            where exists(select 1 from yours.counting where shelf = ?1 and ended is null and began <= date(?2, '+1 day'))
            on conflict do update set seconds = seconds + excluded.seconds, finished = max(finished, excluded.finished),
            series = excluded.series";
        Ok(self.db.run(sql, params![self.folder(), day, hour, about, seconds, done, series])? > 0)
    }

    fn called_now(&self) -> R<Names> {
        let sql = "select place, coalesce(nullif(nickname, ''), title) from series";
        let read = |r: &rusqlite::Row| Ok((Print::of(&r.get::<_, Vec<u8>>(0)?).to_string(), r.get(1)?));
        Ok(self.db.all(sql, [], read)?.into_iter().collect())
    }
    /// Which series these pages are in, and what you call it. A chapter that's gone is still in the one it `was` in.
    fn part_of(&self, about: &[u8], was: &str, names: &Names) -> R<(String, String)> {
        if about == SERVERS.as_bytes() {
            return Ok((SERVERS.into(), "Read from your servers".into()));
        }
        let sql = format!("{} where same = ? limit 1", super::rows::WORK);
        let Some(work) = self.db.one(&sql, [about], Work::read)? else {
            let gone = || (GONE.into(), "No longer on your shelf".into());
            return Ok(names.get(was).map_or_else(gone, |title| (was.into(), title.clone())));
        };
        let sql = "select place, coalesce(nullif(nickname, ''), title) from series
            where id = (select part from work where id = ?)";
        let found = self.db.one(sql, [work.id], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?)))?;
        // One with no series is on its own.
        Ok(found.map_or_else(
            || (Print::of(about).to_string(), work.title),
            |(place, title)| (Print::of(&place).to_string(), title),
        ))
    }

    /// A day later than today is there after flying west over the date line.
    fn spent(&self, from: Option<&str>, to: &str) -> R<Vec<Row>> {
        let sql = "select day, hour, about, seconds, finished, series from yours.spent
            where shelf = ? and day >= ? and day <= date(?, '+1 day')";
        self.db.all(sql, params![self.folder(), from.unwrap_or(""), to], |r| {
            Ok(Row {
                day: r.get(0)?,
                hour: r.get::<_, u8>(1)?.into(),
                about: r.get(2)?,
                seconds: r.get::<_, u32>(3)?.into(),
                finished: r.get(4)?,
                series: r.get(5)?,
            })
        })
    }
    fn sum(&self, rows: Vec<Row>) -> R<Sum> {
        let (mut out, mut known, names) = (Sum::default(), BTreeMap::new(), self.called_now()?);
        for row in rows {
            let key = (row.about.clone(), row.series);
            if !known.contains_key(&key) {
                known.insert(key.clone(), self.part_of(&key.0, &key.1, &names)?);
            }
            let (id, title) = &known[&key];
            let part = out.parts.entry(id.clone()).or_default();
            part.title.clone_from(title);
            part.seconds += row.seconds;
            out.seconds += row.seconds;
            out.hours[row.hour.min(23)] += row.seconds;
            // Looking back at the last page isn't finishing it twice, and reading it again another day is.
            if row.finished {
                part.finished.insert((row.day.clone(), row.about));
            }
            out.days.insert(row.day);
        }
        Ok(out)
    }

    /// The first day counted, and how many days since then, from this one on, weren't counted at all.
    fn missed(&self, from: Option<&str>, to: &str) -> R<(Option<String>, i64)> {
        let sql = "select began, cast(julianday(max(began, ?1)) as integer),
            cast(julianday(min(coalesce(ended, ?2), ?2)) as integer) from yours.counting where shelf = ?3 order by spot";
        let read = |r: &rusqlite::Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?));
        let spans = self.db.all(sql, params![from.unwrap_or("0000-01-01"), to, self.folder()], read)?;
        let (mut missed, mut last) = (0, None::<i64>);
        for (_, began, ended) in &spans {
            if let Some(last) = last.filter(|last| began > last) {
                missed += began - last - 1;
            }
            // One that ended before these days has nothing in them, but the days after it still weren't counted.
            last = Some(last.unwrap_or(began - 1).max((*ended).max(began - 1)));
        }
        let today = self.db.one("select cast(julianday(?) as integer)", [to], |r| r.get::<_, i64>(0))?;
        if let (Some(last), Some(today), false) = (last, today, self.counting()?) {
            missed += (today - last).max(0);
        }
        Ok((spans.into_iter().map(|(began, ..)| began).min(), missed))
    }

    fn added_up(&self, from: Option<&str>, to: &str) -> R<Value> {
        let sum = self.sum(self.spent(from, to)?)?;
        let (since, missed) = self.missed(from, to)?;
        let part = |(id, p): (&String, &Part)| json!({"id":id,"title":p.title,"seconds":p.seconds,"finished":p.finished.len()});
        Ok(json!({
            "on": self.counting()?, "since": since, "missed": missed,
            "seconds": sum.seconds, "days": sum.days.len(), "finished": sum.finished(), "hours": sum.hours,
            "count": sum.parts.len(), "series": sum.parts().into_iter().take(200).map(part).collect::<Vec<_>>(),
        }))
    }

    fn forget_part(&self, series: &str) -> R<()> {
        let sql = "select about, series from yours.spent where shelf = ?";
        let read = |r: &rusqlite::Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, String>(1)?));
        let all: BTreeSet<_> = self.db.all(sql, [self.folder()], read)?.into_iter().collect();
        let names = self.called_now()?;
        for (about, was) in all {
            if self.part_of(&about, &was, &names)?.0 == series {
                let sql = "delete from yours.spent where shelf = ? and about = ? and series = ?";
                self.db.run(sql, params![self.folder(), about, was])?;
            }
        }
        Ok(())
    }
    /// All of it and when it was counted, for every folder, because one that was moved has no other way to be forgotten.
    /// Where it's still on, it starts again from this day. The caller holds the change.
    fn forget_every_shelf(&self, day: &str) -> R<()> {
        self.db.run("delete from yours.spent", [])?;
        self.db.run("delete from yours.counting where ended is not null", [])?;
        self.db.run("update yours.counting set spot = 1, began = ?", [day]).map(drop)
    }
    /// Whether there's anything here to forget.
    pub(super) fn has_stats(&self) -> R<bool> {
        let sql = "select exists(select 1 from yours.spent where shelf = ?1)
            or exists(select 1 from yours.counting where shelf = ?1 and ended is not null)";
        Ok(self.db.one(sql, [self.folder()], |r| r.get(0))? == Some(true))
    }
    /// This shelf's, for somebody who forgets everything they've read on it. The caller holds the change.
    pub(super) fn forget_stats_now(&self) -> R<()> {
        let on = self.counting()?;
        for table in ["spent", "counting"] {
            self.db.run(&format!("delete from yours.{table} where shelf = ?"), [self.folder()])?;
        }
        if on {
            let today = self.db.one("select date('now', 'localtime')", [], |r| r.get::<_, String>(0))?;
            self.start(&today.ok_or("There's no clock")?)?;
        }
        Ok(())
    }

    fn written_out(&self, to: &str) -> R<String> {
        let (since, missed) = self.missed(None, to)?;
        let sum = self.sum(self.spent(None, to)?)?;
        let mut out = format!("Time spent reading\nUp to {to}\n");
        if let Some(since) = since {
            out += &format!("Counted since {since}\n");
        }
        if missed > 0 {
            out += &format!("Not counted for {missed} of the days since then\n");
        }
        out += &format!(
            "\n{} in all\nDays with reading: {}\nChapters finished: {}\n",
            length(sum.seconds),
            sum.days.len(),
            sum.finished()
        );
        let mut months = BTreeMap::<String, u64>::new();
        for row in self.spent(None, to)? {
            *months.entry(row.day.chars().take(7).collect()).or_default() += row.seconds;
        }
        let hours = (0..24).filter(|h| sum.hours[*h] > 0).map(|h| (format!("{h:02}:00"), sum.hours[h]));
        let parts = sum.parts();
        let parts = parts.iter().map(|(_, p)| (p.title.split_whitespace().collect::<Vec<_>>().join(" "), p.seconds));
        for (name, all) in [
            ("By month", months.into_iter().collect::<Vec<_>>()),
            ("By time of day", hours.collect()),
            ("By series", parts.collect()),
        ] {
            out += &format!("\n{name}\n");
            all.iter().for_each(|(what, seconds)| out += &format!("{what}: {}\n", length(*seconds)));
        }
        Ok(out)
    }
}

/// Whole minutes, rounded down, because nobody reads to the second.
fn length(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests;
