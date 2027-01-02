//! Reading stats in words, for a file you asked for.
use crate::{R, shelf::Shelf};
use std::collections::BTreeMap;

impl Shelf {
    pub(super) fn written_out(&self, to: &str) -> R<String> {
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
