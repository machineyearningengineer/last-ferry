//! One line of somebody's list, however the place it came from writes it. This is the only thing the rest of an import knows, so
//! a new place needs a reader that fills these in and nothing more. A file can say the same: `spec/list.schema.json`.

use crate::R;

/// How far along you are with something.
pub(crate) const STATES: [&str; 5] = ["want", "reading", "paused", "dropped", "finished"];
/// Where it is in that order. 0 is that nobody said.
pub(super) fn rank(state: &str) -> i64 {
    STATES.iter().zip(1..).find(|(one, _)| **one == state).map_or(0, |(_, n)| n)
}
/// Whether a list knows better how far along you are, each with the last chapter. Nobody knows how old a list is, so it does if
/// it's further. If it's just as far, then it's whatever comes later, unless you said yours yourself.
pub(super) fn onward((mine, my_last, myself): (&str, f64, bool), (theirs, their_last): (&str, f64)) -> bool {
    !theirs.is_empty()
        && theirs != mine
        && (their_last > my_last || (their_last == my_last && !myself && rank(theirs) > rank(mine)))
}

/// Something you read, watched or want to.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct Row {
    pub(super) title: String,
    pub(super) kind: String,
    /// Where else it's known, the best one first.
    pub(super) links: Vec<String>,
    /// The rest are empty when the list doesn't say.
    pub(super) upto: String,
    pub(super) state: String,
    pub(super) began: String,
    pub(super) ended: String,
    /// Keep a tracker score separate from the reader’s own rating. Some backups omit the scale.
    pub(super) score: String,
    pub(super) scored: bool,
    pub(super) noted: bool,
    /// Input diagnostics don't change a list row's identity or the reader's choices.
    #[serde(skip)]
    pub(super) partial: bool,
}
pub(super) fn score(value: f64, scale: f64) -> String {
    if value > 0.0 && value <= scale { format!("{}/100", value * (100.0 / scale)) } else { String::new() }
}
pub(super) fn valid_score(text: &str) -> bool {
    let number = text.strip_suffix("/100").or_else(|| text.strip_prefix("Mihon "));
    number.and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n > 0.0 && n <= 100.0)
}
/// A whole list.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Where it's from.
    pub(super) from: String,
    pub(super) rows: Vec<Row>,
    /// What can't come in, and why.
    pub(super) odd: Vec<(String, String)>,
}

/// More than anybody has.
const MOST: usize = 200_000;
impl Found {
    pub(super) fn push(&mut self, row: Row) -> R<()> {
        self.rows.push(row);
        self.room()
    }
    /// Leaves out a line, and says why.
    pub(super) fn leave(&mut self, title: &str, why: String) -> R<()> {
        let title = crate::entry::title(title);
        self.odd.push((if title.is_empty() { "Something without a name".into() } else { title }, why));
        self.room()
    }
    fn room(&self) -> R<()> {
        let fits = self.rows.len() + self.odd.len() <= MOST;
        if fits { Ok(()) } else { Err("That list has more in it than anybody could read".into()) }
    }
}

/// The state that a site calls this. Every site has its own words, for reading and for watching.
pub(super) fn state(says: &str) -> &'static str {
    let plain: String = says.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_lowercase()).collect();
    match plain.as_str() {
        "reading" | "watching" | "current" | "rereading" | "rewatching" | "repeating" => "reading",
        "completed" | "finished" | "read" | "watched" => "finished",
        "onhold" | "paused" => "paused",
        "dropped" => "dropped",
        "plantoread" | "plantowatch" | "planning" => "want",
        _ => "",
    }
}
/// A day, from its parts. A part that's 0 isn't known, and nothing after it counts.
pub(super) fn date(year: u64, month: u64, day: u64) -> String {
    match (year, month, day) {
        (0, ..) => String::new(),
        (y, 0, _) => format!("{y:04}"),
        (y, m, 0) => format!("{y:04}-{m:02}"),
        (y, m, d) => format!("{y:04}-{m:02}-{d:02}"),
    }
}
/// The day that many milliseconds after 1970 began, in UTC.
pub(crate) fn day(ms: i64) -> String {
    let Some(days) = u64::try_from(ms).ok().filter(|ms| *ms > 0).map(|ms| ms / 86_400_000) else {
        return String::new();
    };
    // Years are counted from March, so a leap day is the last one.
    let from = days + 719_468;
    let (era, of_era) = (from / 146_097, from % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    date(year + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_the_one_on_the_calendar() {
        let days =
            [(0, ""), (-5, ""), (1, "1970-01-01"), (951_782_400_000, "2000-02-29"), (951_868_800_000, "2000-03-01")];
        for (ms, says) in days {
            assert_eq!(day(ms), says);
        }
        assert_eq!(day(1_735_603_200_000), "2024-12-31");
        assert_eq!([date(2019, 0, 4), date(2019, 5, 0), date(0, 5, 3)], ["2019", "2019-05", ""]);
    }
    #[test]
    fn completed_read_and_watched_mean_the_same() {
        assert_eq!(["Completed", "read", "Watched", "COMPLETED"].map(state), ["finished"; 4]);
        assert_eq!(["Plan to Read", "Plan to Watch", "PLANNING"].map(state), ["want"; 3]);
        assert_eq!(
            ["On-Hold", "PAUSED", "Dropped", "CURRENT", "7"].map(state),
            ["paused", "paused", "dropped", "reading", ""]
        );
    }
}
