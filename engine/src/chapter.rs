//! Which chapter a comic is, and which edition of it. File names are written by strangers, so this only decides
//! what's listed together. When it isn't sure, both are listed.
use crate::order;
use crate::{about::About, find::fold};
use number::{Number, ONE, Sort, cut, numbers, part, said, value};
use std::collections::BTreeMap;

mod number;
mod pictures;
pub(crate) use pictures::{cover, jacket};

/// What a name says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Told {
    /// Whatever comes before the number, besides the series and who made it. "Side Story" in "Side Story 3".
    pub(crate) front: String,
    /// Only the same chapter if this matches too.
    pub(crate) only: String,
    pub(crate) volume: Option<u32>,
    pub(crate) number: Option<u32>,
    /// The second try at the same chapter by the same people is 2.
    pub(crate) revision: u32,
    /// Who translated it or put it together.
    pub(crate) maker: String,
    pub(crate) lang: String,
    /// What to show, such as "Chapter 10.5".
    pub(crate) label: String,
    /// A chapter's own name, if it has one.
    pub(crate) name: String,
}

/// Words in brackets that say how it was made, not who made it.
const HOW: &[&str] = &[
    "digital",
    "hd",
    "hq",
    "lq",
    "mq",
    "c2c",
    "web",
    "webrip",
    "raw",
    "color",
    "colored",
    "colour",
    "coloured",
    "fixed",
    "f",
    "official",
    "complete",
    "uncensored",
    "oneshot",
    "one shot",
    "end",
];
const TONGUES: &[&str] = &[
    "ar", "bg", "bn", "ca", "cs", "da", "de", "el", "en", "es", "fa", "fi", "fr", "he", "hi", "hu", "id", "it", "ja",
    "jp", "ko", "kr", "ms", "nl", "no", "pl", "pt", "ro", "ru", "sr", "sv", "th", "tl", "tr", "uk", "vi", "zh",
];
/// "EN", "en-US" and "en" are one language. Where a region changes how it's written, it stays.
pub(crate) fn tongue(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_lowercase().replace('_', "-");
    let (first, rest) = code.split_once('-').unwrap_or((&code, ""));
    let fits = TONGUES.contains(&first) && rest.len() <= 4 && rest.bytes().all(|b| b.is_ascii_alphanumeric());
    let first = match first {
        "jp" => "ja",
        "kr" => "ko",
        other => other,
    };
    let region = !rest.is_empty() && ["pt", "zh", "es"].contains(&first);
    fits.then(|| if region { format!("{first}-{rest}") } else { first.to_string() })
}
/// Takes out everything in brackets, and keeps what it says.
fn unwrapped(name: &str, told: &mut Told) -> Vec<char> {
    let (mut out, mut inside, mut how) = (vec![], None::<(char, Vec<char>)>, false);
    let mut last = String::new();
    for c in name.chars() {
        let c = match c {
            '０'..='９' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            '【' => '[',
            '】' => ']',
            c => c,
        };
        match &mut inside {
            None if c == '[' || c == '(' => inside = Some((if c == '[' { ']' } else { ')' }, vec![])),
            None => {
                if c.is_alphanumeric() {
                    last.clear();
                }
                out.push(c);
            }
            Some((end, held)) if c == *end => {
                let (text, folded) = (said(held), fold(&said(held)));
                let hex = text.len() == 8 && text.bytes().all(|b| b.is_ascii_hexdigit());
                let found = numbers(held);
                let counts =
                    matches!(found.as_slice(), [n] if n.sort != Sort::Bare && n.from == 0 && n.to == held.len());
                if counts && *end == ')' && matches!(held.first(), Some('v' | 'V')) {
                    // "c012 (v03)" is in volume 3. "012 [v3]" is the third try.
                    out.extend(" vol".chars().chain(held.iter().skip(1).copied()).chain([' ']));
                } else if counts {
                    out.extend([' '].iter().chain(held.iter()).chain(&[' ']));
                } else if let Some(lang) = tongue(&text) {
                    told.lang = lang;
                } else if hex
                    || folded.is_empty()
                    || folded.bytes().all(|b| b.is_ascii_digit())
                    || HOW.contains(&&*folded)
                {
                    how = true;
                } else if *end == ']' {
                    if told.maker.is_empty() {
                        told.maker = text;
                    }
                } else if how {
                    last = text; // "(Digital) (Somebody)", as long as nothing comes after it
                } else {
                    out.extend(['('].iter().chain(held.iter()).chain(&[')']));
                }
                inside = None;
                out.push(' ');
            }
            Some((_, held)) => held.push(c),
        }
    }
    if let Some((_, held)) = inside {
        out.extend(held); // never closed, so it wasn't a bracket
    }
    if told.maker.is_empty() {
        told.maker = last;
    }
    out.drain(..out.iter().take_while(|c| c.is_whitespace()).count());
    out
}
/// How much of the start of `text` is the series saying its own name.
fn itself(text: &[char], series: &str) -> usize {
    let same = |a: &char, b: char| (if *a == '_' { ' ' } else { *a }).to_lowercase().eq(b.to_lowercase());
    let long = series.chars().count();
    let fits = long > 0 && text.len() >= long && text.iter().zip(series.chars()).all(|(a, b)| same(a, b));
    if fits && text.get(long).is_none_or(|c| !c.is_alphanumeric()) { long } else { 0 }
}
fn trimmed(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || "-:–—.,_~".contains(c)).to_string()
}

/// `series` is what its folder is called. A comic that isn't in one is itself, whatever numbers are in its name.
pub(crate) fn read(title: &str, series: Option<&str>, about: Option<&About>) -> Told {
    let mut told = Told { revision: 1, ..Told::default() };
    let mut text = unwrapped(title, &mut told);
    let plain = |text: &[char]| said(&text.iter().map(|c| if *c == '_' { ' ' } else { *c }).collect::<Vec<_>>());
    if let Some(series) = series {
        // "Somebody_Chapter 5", the way some apps save it.
        let start = itself(&text, series);
        let marks = |at: &usize| {
            text.get(*at) == Some(&'_')
                && numbers(cut(&text, at + 1, text.len())).first().is_some_and(|n| n.from == 0 && n.sort != Sort::Bare)
        };
        let cut_at = (0..text.len()).find(marks).filter(|_| start == 0);
        if let Some(at) = cut_at {
            if told.maker.is_empty() {
                told.maker = plain(cut(&text, 0, at));
            }
            text.drain(..=at);
        }
        text.drain(..start);
        text.iter_mut().filter(|c| **c == '_').for_each(|c| *c = ' ');
        number(&text, &mut told);
    } else {
        told.front = fold(&plain(&text));
        told.label = title.to_string();
        told.name = about.map(|a| a.title.clone()).unwrap_or_default();
    }
    if told.label.is_empty() {
        told.label = if plain(&text).is_empty() { title.to_string() } else { plain(&text) };
    }
    if let (Some(about), true) = (about, series.is_some()) {
        corrected(&mut told, about, series.unwrap_or(""));
    }
    if let Some(about) = about {
        for (mine, theirs) in [(&mut told.maker, &about.maker), (&mut told.lang, &about.lang)] {
            if !theirs.is_empty() {
                mine.clone_from(theirs);
            }
        }
    }
    if fold(&told.name) == fold(&told.label) || fold(&told.name) == fold(title) {
        told.name.clear();
    }
    told
}
/// What the series is called, going by the name of one of its files. That's whatever comes before the number.
pub(crate) fn of_which(title: &str) -> String {
    let text = unwrapped(title, &mut Told::default());
    let all = numbers(&text);
    let first = all.iter().find(|n| n.sort != Sort::Bare).or(all.last()).map_or(text.len(), |n| n.from);
    let name = trimmed(&said(cut(&text, 0, first)).replace('_', " "));
    if name.is_empty() { title.to_string() } else { name }
}
fn number(text: &[char], told: &mut Told) {
    let all = numbers(text);
    let first = |fits: fn(&Sort) -> bool| all.iter().find(|n| fits(&n.sort)).copied();
    let volume = first(|s| *s == Sort::Volume);
    let mut chapter = first(|s| matches!(s, Sort::Chapter(w) if *w != "Part"))
        .or_else(|| first(|s| *s == Sort::Bare))
        .or_else(|| first(|s| matches!(s, Sort::Chapter(_))));
    if let Some(again) = first(|s| *s == Sort::Again) {
        told.revision = again.value / ONE;
    }
    if let Some(n) = &mut chapter
        && let Some((count, stop)) = part(cut(text, n.to, text.len()))
    {
        n.value += count * if n.value.is_multiple_of(ONE) { 100 } else { 10 };
        n.to += stop;
    }
    // What's left once the numbers are out.
    let mut blank = text.to_vec();
    let used = all.iter().filter(|n| n.sort == Sort::Again).chain(&volume).chain(&chapter);
    used.for_each(|n| blank.iter_mut().take(n.to).skip(n.from).for_each(|c| *c = ' '));
    let Some(key) = chapter.or(volume) else {
        told.front = fold(&said(text));
        if ["prologue", "prolog"].contains(&&*told.front) {
            (told.number, told.front) = (Some(0), String::new());
        }
        return;
    };
    told.front = fold(&said(cut(&blank, 0, key.from)));
    let rest = said(cut(&blank, key.to, blank.len()));
    let kind = |word: &str, n: u32| {
        if told.front.is_empty() { format!("{word} {}", shown(n)) } else { said(cut(text, 0, key.to)) }
    };
    told.volume = volume.map(|v| v.value);
    told.label = match chapter {
        Some(Number { sort: Sort::Chapter(word), value, .. }) => kind(word, value),
        Some(n) => kind("Chapter", n.value),
        None => kind("Volume", key.value),
    };
    if let Some(n) = chapter {
        let folded = fold(&rest);
        let first = folded.split(' ').next().unwrap_or("");
        let extra = ["extra", "omake", "special", "bonus", "side"].contains(&first) && n.value.is_multiple_of(ONE);
        told.number = Some(n.value + if extra { 900 } else { 0 });
        // "3 Wishes" and "3 Kings" aren't two editions of chapter 3.
        if n.sort == Sort::Bare && rest.starts_with(char::is_alphanumeric) {
            told.only = folded;
        }
    } else {
        told.only = fold(&rest);
    }
    told.name = trimmed(&rest);
}
/// What the comic says about itself beats what its file is called.
fn corrected(told: &mut Told, about: &About, series: &str) {
    let digits: Vec<char> = about.number.chars().collect();
    if let Some((n, _)) = value(&digits, 0).filter(|(_, to)| *to == digits.len())
        && told.number != Some(n)
    {
        if told.number.is_none() {
            (told.front, told.only) = (String::new(), String::new());
            if told.name.is_empty() {
                told.name = std::mem::take(&mut told.label);
            }
        }
        (told.number, told.label) = (Some(n), format!("Chapter {}", shown(n)));
    }
    told.volume = told.volume.or(about.volume.map(|v| v * ONE));
    if !about.title.is_empty() {
        let mut other = Told::default();
        number(&about.title.chars().collect::<Vec<_>>(), &mut other);
        told.name =
            if other.number.is_some() && other.number == told.number { other.name } else { about.title.clone() };
    }
    let folder = fold(series);
    if !about.series.is_empty() && !about.series.iter().any(|s| fold(s) == folder) {
        told.only = format!("{} {}", about.series.iter().map(|s| fold(s)).collect::<Vec<_>>().join(" "), told.only);
    }
}
/// Whether a folder is only a volume of the one above it, like "Volume 3".
pub(crate) fn volume(folder: &str) -> bool {
    let told = read(folder, Some(""), None);
    told.volume.is_some() && told.number.is_none() && told.front.is_empty() && told.only.is_empty()
}
/// A whole chapter number or a decimal with up to three places.
pub(crate) fn written_number(s: &str) -> Option<u32> {
    if !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let (n, end) = value(&s.chars().collect::<Vec<_>>(), 0)?;
    (end == s.len()).then_some(n)
}
/// 10,500 is "10.5".
pub(crate) fn shown(n: u32) -> String {
    let text = format!("{}.{:03}", n / ONE, n % ONE);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Where a work goes in its series. Works with the same key are editions of one chapter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    /// Its byte order is the reading order.
    pub(crate) key: Vec<u8>,
    /// How many whole chapters are missing just before this one.
    pub(crate) missing: u32,
}
/// More than this and it's probably a date or a year.
const GAP: u32 = 200;
/// How many whole chapters are missing between two that follow each other.
pub(crate) fn gap(before: (&str, Option<u32>), after: (&str, Option<u32>)) -> u32 {
    let ((a, Some(from)), (b, Some(to))) = (before, after) else { return 0 };
    let missing = (to / ONE).saturating_sub(from / ONE + 1);
    if a == b && missing <= GAP { missing } else { 0 }
}
/// Puts a whole series in order. Some series start again at chapter 1 in every volume. The rest count straight through,
/// and then it doesn't matter if only some people wrote down the volume.
pub(crate) fn arrange(all: &[Told]) -> Vec<Slot> {
    let mut volumes = BTreeMap::new();
    let again = all
        .iter()
        .filter(|t| t.number.is_some() && t.volume.is_some())
        .any(|t| *volumes.entry((&t.front, &t.only, t.number)).or_insert(t.volume) != t.volume);
    let mut keyed: BTreeMap<Vec<u8>, (&Told, u32)> = BTreeMap::new();
    let key = |t: &Told| {
        let mut key = order::key(&t.front);
        let volume = t.volume.unwrap_or(u32::MAX);
        match (t.number, t.volume) {
            (None, Some(v)) => key.extend([&[0][..], &v.to_be_bytes()].concat()),
            (Some(n), _) => {
                key.extend([&[1][..], &(if again { volume } else { 0 }).to_be_bytes(), &n.to_be_bytes()].concat())
            }
            (None, None) => key.push(2),
        }
        key.extend(t.only.bytes().chain([0]));
        key
    };
    let keys: Vec<Vec<u8>> = all.iter().map(key).collect();
    for (key, told) in keys.iter().zip(all) {
        keyed.entry(key.clone()).or_insert((told, 0));
    }
    let mut last: Option<&Told> = None;
    for (told, missing) in keyed.values_mut() {
        if let Some(before) = last.filter(|l| !again || l.volume == told.volume) {
            *missing = gap((&before.front, before.number), (&told.front, told.number));
        }
        last = Some(told);
    }
    let missing = |key: &Vec<u8>| keyed.get(key).map_or(0, |(_, n)| *n);
    keys.iter().map(|key| Slot { missing: missing(key), key: key.clone() }).collect()
}

#[cfg(test)]
mod tests;
