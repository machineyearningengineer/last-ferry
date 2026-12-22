//! Numbers in a name, and what each one counts.

/// Numbers are kept in thousandths, so 10.5 is 10,500.
pub(super) const ONE: u32 = 1000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Sort {
    Volume,
    Chapter(&'static str),
    Again,
    Bare,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Number {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) sort: Sort,
    pub(super) value: u32,
}
/// A slice that's empty when it can't be had.
pub(super) fn cut(text: &[char], from: usize, to: usize) -> &[char] {
    text.get(from..to.max(from)).unwrap_or(&[])
}
pub(super) fn said(text: &[char]) -> String {
    text.iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn digits(text: &[char], from: usize) -> usize {
    cut(text, from, text.len()).iter().take_while(|c| c.is_ascii_digit()).count()
}
/// "10", "10.5" or "10a", and where it stops. A letter is a tenth, so 10a comes after 10 and before 11.
pub(super) fn value(text: &[char], from: usize) -> Option<(u32, usize)> {
    let read = |a, b| said(cut(text, a, b)).parse::<u32>().ok();
    let end = from + digits(text, from);
    let whole = read(from, end).filter(|_| (1..=6).contains(&(end - from)))? * ONE;
    let more = if text.get(end) == Some(&'.') { digits(text, end + 1) } else { 0 };
    if (1..=3).contains(&more) {
        return Some((whole + read(end + 1, end + 1 + more)? * 10u32.pow(3 - more as u32), end + 1 + more));
    }
    let alone = text.get(end + 1).is_none_or(|c| !c.is_alphanumeric());
    Some(match text.get(end).map(char::to_ascii_lowercase) {
        Some(c @ 'a'..='i') if alone => (whole + (u32::from(c) - u32::from('a') + 1) * 100, end + 1),
        _ => (whole, end),
    })
}
fn sort(word: &str, near: bool, after_digit: bool) -> Sort {
    match word {
        "vol" | "volume" | "tome" | "tomo" | "band" | "том" | "season" | "saison" | "temporada" => Sort::Volume,
        "v" if near && after_digit => Sort::Again,
        "v" | "s" | "t" if near => Sort::Volume,
        "c" if near => Sort::Chapter("Chapter"),
        "ch" | "chap" | "chapter" | "chapitre" | "capitulo" | "capítulo" | "cap" | "kapitel" | "глава" => {
            Sort::Chapter("Chapter")
        }
        "e" if near => Sort::Chapter("Episode"),
        "ep" | "episode" => Sort::Chapter("Episode"),
        "issue" | "#" => Sort::Chapter("Issue"),
        "part" => Sort::Chapter("Part"),
        "ver" | "version" | "rev" => Sort::Again,
        _ => Sort::Bare,
    }
}
/// Every number, and the word that says what it counts.
pub(super) fn numbers(text: &[char]) -> Vec<Number> {
    let (mut out, mut at): (Vec<Number>, usize) = (vec![], 0);
    while at < text.len() {
        let Some((value, mut to)) = value(text, at) else {
            at += digits(text, at).max(1);
            continue;
        };
        let back =
            |from: usize, is: fn(&char) -> bool| from - cut(text, 0, from).iter().rev().take_while(|c| is(c)).count();
        let gap = back(at, |c| " .:-#".contains(*c));
        let begin = back(gap, |c| c.is_alphabetic());
        let word = cut(text, begin, gap).iter().flat_map(|c| c.to_lowercase()).collect::<String>();
        let near = cut(text, gap, at).iter().all(|c| *c == '.');
        let after_digit = begin.checked_sub(1).and_then(|i| text.get(i)).is_some_and(char::is_ascii_digit);
        let next = text.get(to).filter(|c| **c != ' ').or_else(|| text.get(to + 1));
        let (from, sort) = match next {
            Some('巻' | '卷' | '권') => (at, Sort::Volume),
            Some('話' | '话' | '화' | '章' | '回' | '회') => (at, Sort::Chapter("Chapter")),
            _ if cut(text, gap, at).contains(&'#') => (gap, Sort::Chapter("Issue")),
            _ => match sort(&word, near, after_digit) {
                Sort::Bare => (at, Sort::Bare),
                // "Chapter 5 v2" is chapter 5 again, not volume 2.
                Sort::Volume if word == "v" && out.iter().any(|n| matches!(n.sort, Sort::Chapter(_))) => {
                    (begin, Sort::Again)
                }
                sort => (begin, sort),
            },
        };
        let from = if from == at && word.ends_with('第') { gap - 1 } else { from };
        if from == at || word.ends_with('第') {
            to += usize::from(sort != Sort::Bare) * (1 + usize::from(text.get(to) == Some(&' ')));
        }
        out.push(Number { from, to: to.min(text.len()), sort, value });
        at = to.max(at + 1);
    }
    out
}

/// "Part 2" or "Part II" straight after a chapter's number, and where it stops.
pub(super) fn part(text: &[char]) -> Option<(u32, usize)> {
    let start = text.iter().position(|c| c.is_alphanumeric())?;
    let word = |from: usize| from + cut(text, from, text.len()).iter().take_while(|c| c.is_alphanumeric()).count();
    let end = word(start);
    let next = end + cut(text, end, text.len()).iter().take_while(|c| " .".contains(**c)).count();
    let stop = word(next);
    let count = match said(cut(text, next, stop)).to_lowercase().as_str() {
        "i" => 1,
        "ii" => 2,
        "iii" => 3,
        "iv" => 4,
        "v" => 5,
        "vi" => 6,
        n => n.parse().ok().filter(|n| (1..10).contains(n))?,
    };
    (said(cut(text, start, end)).eq_ignore_ascii_case("part")).then_some((count, stop))
}
