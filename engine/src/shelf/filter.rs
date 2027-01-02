//! A few words for which comics you want: `tag:horror -is:read by:miura added:month`. The search box, the views you keep and
//! agents all use the same ones, and pressing a button writes them too.
//!
//! Every filter has to hold. Commas mean any of these, a dash in front means not, and quotes keep words together. Anything else
//! is part of a name. A filter that says something it can't is left out and named, because somebody may still be typing it.
mod offers;

use super::{Rating, Sees, Shelf, Stage};
use crate::{
    R,
    about::Kind,
    find::{fold, plain},
    history::day,
};
use rusqlite::{Row, params};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Key {
    Is,
    Rated,
    Tag,
    By,
    Lang,
    Translator,
    Pile,
    From,
    Added,
    Opened,
}
impl Key {
    const ALL: [Key; 10] = [
        Key::Is,
        Key::Rated,
        Key::Tag,
        Key::By,
        Key::Lang,
        Key::Translator,
        Key::Pile,
        Key::From,
        Key::Added,
        Key::Opened,
    ];
    pub(crate) fn name(self) -> &'static str {
        ["is", "rated", "tag", "by", "lang", "translator", "pile", "from", "added", "opened"][self as usize]
    }
    /// What it can say, if that's only a few things.
    fn can(self) -> &'static [&'static str] {
        match self {
            Key::Is => &["new", "reading", "read", "unread", "updated", "saved", "private", "nocopy"],
            Key::Rated => &["loved", "liked", "no", "none"],
            Key::Added | Key::Opened => &["today", "week", "month", "year"],
            _ => &[],
        }
    }
    fn takes(self, value: &str) -> bool {
        let date = matches!(self, Key::Added | Key::Opened)
            && [4, 7, 10].contains(&value.len())
            && value.bytes().enumerate().all(|(n, b)| if n == 4 || n == 7 { b == b'-' } else { b.is_ascii_digit() });
        date || self.can().is_empty() || self.can().contains(&value)
    }
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Filter {
    pub(crate) key: Key,
    pub(crate) not: bool,
    pub(crate) any: Vec<String>,
}
impl Filter {
    /// As it would be typed.
    pub(crate) fn text(&self) -> String {
        let one = |value: &String| {
            let split = value.contains(|c: char| c.is_whitespace() || c == ',');
            if split { format!("\"{value}\"") } else { value.clone() }
        };
        let all = self.any.iter().map(one).collect::<Vec<_>>().join(",");
        format!("{}{}:{all}", if self.not { "-" } else { "" }, self.key.name())
    }
}
/// What was asked for: the filters, the rest, which is a name, and what made no sense.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Asks {
    pub(crate) all: Vec<Filter>,
    pub(crate) words: String,
    pub(crate) odd: Vec<String>,
}
fn quote(c: char) -> bool {
    matches!(c, '"' | '“' | '”')
}
/// Cut wherever `at` says, but never inside quotes.
fn cut(text: &str, at: impl Fn(char) -> bool) -> Vec<String> {
    let (mut all, mut inside) = (vec![String::new()], false);
    for c in text.chars() {
        inside ^= quote(c);
        match all.last_mut() {
            _ if !inside && at(c) => all.push(String::new()),
            Some(last) => last.push(c),
            None => {}
        }
    }
    all.retain(|one| !one.is_empty());
    all
}
impl Asks {
    pub(crate) fn read(text: &str) -> Asks {
        let (mut out, mut words) = (Asks::default(), vec![]);
        for word in cut(text, char::is_whitespace).into_iter().take(100) {
            let bare = word.strip_prefix('-').unwrap_or(&word);
            let known = bare.split_once(':').and_then(|(key, value)| {
                Some((Key::ALL.into_iter().find(|one| key.eq_ignore_ascii_case(one.name()))?, value))
            });
            // “Re:Zero” is a name.
            let Some((key, value)) = known else {
                words.push(word.replace(quote, ""));
                continue;
            };
            let clean = |one: String| one.replace(quote, "").trim().to_string();
            let any = cut(value, |c| c == ',').into_iter().map(clean).filter(|one| !one.is_empty());
            let small = |one: String| if key.can().is_empty() { one } else { one.to_lowercase() };
            let any: Vec<String> = any.map(small).collect();
            if any.is_empty() || !any.iter().all(|one| key.takes(one)) {
                let can = if key.can().is_empty() { "something".into() } else { key.can().join(", ") };
                out.odd.push(format!("`{}:` can be {can}", key.name()));
            } else {
                out.all.push(Filter { key, not: bare.len() < word.len(), any });
            }
        }
        out.words = words.join(" ");
        out
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty() && self.words.is_empty()
    }
}

/// Whether you're reading a series and it has a whole new chapter since you last opened it. Another edition of a chapter that
/// was already here isn't one, and neither is anything you've finished. A file only just written has no time yet.
macro_rules! gained {
    () => {
        "(stage = 1 and seen > 0 and came > seen * 1000000 and exists(select 1 from chapter c where c.part = series.id \
         and c.done = 0 and (select min(iif(f.changed < 0, 9223372036854775807, f.changed)) from work w \
         join file f on f.work = w.id where w.chapter = c.id) > series.seen * 1000000))"
    };
}
/// What a filter needs to know of a series.
pub(super) struct Seen {
    pub(super) id: i64,
    stage: i64,
    pub(super) lacks: bool,
    private: bool,
    rating: String,
    seen: i64,
    came: i64,
    gained: bool,
}
impl Seen {
    pub(super) const COLUMNS: &str = concat!("stage, lacks, private, rating, seen, came, ", gained!());
    /// Only the series that gained something.
    pub(super) const GAINED: &str = gained!();
    pub(super) fn at(&self, stage: Stage) -> bool {
        self.stage == stage as i64
    }
    /// From where those begin.
    pub(super) fn read(r: &Row, id: i64, from: usize) -> rusqlite::Result<Seen> {
        Ok(Seen {
            id,
            stage: r.get(from)?,
            lacks: r.get(from + 1)?,
            private: r.get(from + 2)?,
            rating: r.get(from + 3)?,
            seen: r.get(from + 4)?,
            came: r.get::<_, i64>(from + 5)? / 1_000_000,
            gained: r.get(from + 6)?,
        })
    }
}
/// A filter, with everything it needs looked up.
enum Test {
    Is(Filter),
    /// These, and whether it's not these.
    In(HashSet<i64>, bool),
}
pub(super) struct Tests(Vec<Test>, i64);

impl Shelf {
    pub(super) fn tests(&self, asks: &Asks, sees: Sees) -> R<Tests> {
        let mut all = vec![];
        for one in &asks.all {
            let mut these = HashSet::new();
            for value in &one.any {
                let folded = fold(value);
                match one.key {
                    Key::Tag => {
                        let sql = "select part from name where kind = ? and folded = ? and yours >= 0";
                        these.extend(self.db.all(sql, params![Kind::Tag as i64, folded], |r| r.get::<_, i64>(0))?);
                    }
                    Key::By => these.extend(self.named(&folded, &[Kind::Person], sees)?),
                    Key::Pile => {
                        let piles = self
                            .piles()?
                            .into_iter()
                            .filter(|pile| pile.shows() && plain(&pile.title()) == plain(value));
                        these.extend(piles.flat_map(|pile| pile.all).filter_map(|one| one.part));
                    }
                    Key::From => {
                        these.extend(self.people()?.into_iter().filter(|one| one.is(value)).flat_map(|one| one.series));
                    }
                    Key::Translator => {
                        let sql = "select distinct part from work where maker collate nocase > '' and maker = ? collate nocase";
                        these.extend(self.db.all(sql, [value], |r| r.get::<_, i64>(0))?);
                    }
                    Key::Lang => {
                        // Brazilian Portuguese is Portuguese too.
                        let sql =
                            "select distinct part from work where lang = ?1 or (lang > ?1 || '-' and lang < ?1 || '.')";
                        these.extend(self.db.all(sql, [value.to_lowercase()], |r| r.get::<_, i64>(0))?);
                    }
                    Key::Is | Key::Rated | Key::Added | Key::Opened => {}
                }
            }
            all.push(match one.key {
                Key::Is | Key::Rated | Key::Added | Key::Opened => Test::Is(one.clone()),
                _ => Test::In(these, one.not),
            });
        }
        let words = fold(&asks.words);
        if !words.is_empty() {
            let kinds = [Kind::Series, Kind::Work, Kind::Also, Kind::Person, Kind::Tag];
            all.push(Test::In(self.named(&words, &kinds, sees)?.into_iter().collect(), false));
        }
        Ok(Tests(all, i64::try_from(crate::answers::now())?.saturating_mul(1000)))
    }
}
impl Tests {
    /// The fewest series it could be, if a filter names them.
    pub(super) fn only(&self) -> Option<&HashSet<i64>> {
        let these = self.0.iter().filter_map(|one| if let Test::In(these, false) = one { Some(these) } else { None });
        these.min_by_key(|these| these.len())
    }
    pub(super) fn pass(&self, it: &Seen) -> bool {
        self.0.iter().all(|one| match one {
            Test::In(these, not) => these.contains(&it.id) != *not,
            Test::Is(one) => one.any.iter().any(|value| self.is(one.key, value, it)) != one.not,
        })
    }
    fn is(&self, key: Key, value: &str, it: &Seen) -> bool {
        let since = |at: i64| {
            let days =
                [("today", 1), ("week", 7), ("month", 30), ("year", 365)].iter().find(|(name, _)| *name == value);
            at > 0
                && match days {
                    Some((_, days)) => at > self.1 - days * 86_400_000,
                    None => day(at).starts_with(value),
                }
        };
        match (key, value) {
            (Key::Is, "new") => it.at(Stage::New),
            (Key::Is, "reading") => it.at(Stage::Reading),
            (Key::Is, "read") => it.at(Stage::Read),
            (Key::Is, "unread") => !it.at(Stage::Read),
            (Key::Is, "updated") => it.gained,
            (Key::Is, "saved") => !it.lacks,
            (Key::Is, "private") => it.private,
            // Those are only remembered, so `remembered` lists them.
            (Key::Is, "nocopy") => false,
            (Key::Rated, "none") => Rating::read(&it.rating).is_none(),
            (Key::Rated, _) => it.rating == value,
            (Key::Added, _) => since(it.came),
            (Key::Opened, _) => since(it.seen),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
