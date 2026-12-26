//! What a comic is called in a list somebody says yes to. Strangers write the names, so one mustn't look like another, or like
//! part of the list.
use super::{Series, Shelf, Work};
use crate::R;
use std::{
    collections::{HashMap, hash_map::Entry},
    path::Path,
};

/// How often each name is on the shelf, as it would be shown.
type Often = HashMap<String, usize>;
/// Names for a few lines. If a name could mean two things, it says where on the disk this one is.
pub(crate) struct Names<'a> {
    shelf: &'a Shelf,
    series: Often,
    /// The works in the series that came up so far.
    works: HashMap<i64, Often>,
    places: bool,
}
fn often(all: impl Iterator<Item = String>) -> Often {
    let mut often = Often::new();
    all.for_each(|name| *often.entry(name).or_default() += 1);
    often
}
fn clear(name: &str, all: &Often) -> bool {
    !name.contains(CUT) && !mixed(name) && all.get(name).is_none_or(|n| *n == 1)
}
/// Letters from two alphabets that share shapes, or an accent or part of a letter kept on its own, can look just like another name.
fn mixed(name: &str) -> bool {
    let twin = |c| matches!(c, '\u{370}'..='\u{52f}');
    name.chars().any(|c| matches!(c, '\u{300}'..='\u{36f}' | '\u{1100}'..='\u{11ff}' | '\u{3099}' | '\u{309a}'))
        || name.contains(twin) && name.contains(|c: char| c.is_ascii_alphabetic())
}
fn label(work: &Work) -> String {
    let by = if work.maker.is_empty() { String::new() } else { format!(", by {}", shown(&work.maker)) };
    // On its own, it may be called anything, and so may its series.
    let name = if work.series.is_some() { &work.label } else { &work.title };
    format!("{}{by}", shown(name))
}
impl Shelf {
    /// A work for a person, whichever of its files is meant.
    pub(crate) fn titled(&self, work: &Work) -> String {
        let by = if work.maker.is_empty() { String::new() } else { format!(", by {}", flat(&work.maker)) };
        let name = work.series.as_ref().map_or(flat(&work.title), |s| format!("{}, {}", flat(s), flat(&work.label)));
        format!("{name}{by}")
    }
    pub(crate) fn told_apart(&self) -> R<Names<'_>> {
        let all = self.db.all("select title from series", [], |r| r.get::<_, String>(0))?;
        Ok(Names {
            shelf: self,
            series: often(all.iter().map(|title| shown(title))),
            works: HashMap::new(),
            places: false,
        })
    }
}
impl Names<'_> {
    /// Says where everything is, for what can't be undone.
    pub(crate) fn with_places(self) -> Self {
        Self { places: true, ..self }
    }
    pub(crate) fn series(&self, series: &Series) -> String {
        let name = shown(&series.title);
        let place = String::from_utf8_lossy(&series.place);
        if !self.places && clear(&name, &self.series) { name } else { format!("{name} in {}", quoted(&place)) }
    }
    pub(crate) fn work(&mut self, work: &Work) -> R<String> {
        let label = label(work);
        let Some(series) = self.shelf.series_of(work.id)? else { return Ok(label) };
        let all = match self.works.entry(series.id) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(often(self.shelf.all_in(&series)?.iter().map(self::label))),
        };
        let title = shown(&series.title);
        let name = if work.series.is_some() { format!("{title}, {label}") } else { label.clone() };
        if !self.places && clear(&label, all) && clear(&title, &self.series) {
            return Ok(name);
        }
        let files = self.shelf.files_of(work.id)?;
        let at = files.first().map(|at| at.strip_prefix(&self.shelf.root).unwrap_or(at)).unwrap_or(Path::new(""));
        Ok(format!("{name} in {}", quoted(&at.display().to_string())))
    }
}

/// How much of a name goes on one line: this many letters from the start, and from the end, where the number is.
const LONG: [usize; 2] = [60, 25];
const CUT: char = '…';
/// A name somebody else wrote. The quotes show where it starts and ends, so it can't pass for the rest of the line.
pub(crate) fn shown(text: &str) -> String {
    quoted(&flat(text))
}
/// Enough of an id to tell two things apart.
pub(crate) fn short(id: &str) -> String {
    id.chars().take(8).collect()
}
/// Strangers write titles. One can't start a new line in a list, turn it around or push the rest of it away.
pub(super) fn flat(text: &str) -> String {
    let clean: String = text.chars().map(|c| if odd(c) { ' ' } else { c }).collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let ([start, end], all) = (LONG, words.chars().count());
    if all <= start + end + 1 {
        return words;
    }
    words.chars().take(start).chain([CUT]).chain(words.chars().skip(all - end)).collect()
}
/// Something an agent wrote, exactly. It's in quotes, and what can't be seen is spelt out, so it can't look like part of
/// the list or like something it isn't.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::from("“");
    for c in text.chars() {
        if odd(c) || matches!(c, '“' | '”' | '\\') || (c.is_whitespace() && c != ' ') {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out + "”"
}
/// Letters nobody can see, and ones that turn the rest around.
fn odd(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}')
        || matches!(c, '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
        || matches!(c, '\u{2800}' | '\u{fe00}'..='\u{fe0f}' | '\u{fff9}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}')
}
