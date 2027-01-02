//! Finding a name, however it was typed and in any language. Nothing here learns or guesses at meaning, so the same
//! words always find the same things.
mod latin;
pub(crate) use latin::latin;
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

/// The same name without capitals, accents, punctuation or fancy letters. Hangul comes apart into its strokes, so half a
/// syllable already matches. Katakana becomes hiragana.
pub(crate) fn fold(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.nfkd().flat_map(char::to_lowercase).flat_map(|c| c.nfkd()) {
        match c {
            // Accents, and the vowel points Arabic and Hebrew usually leave out.
            '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5c7}' | '\u{640}' | '\u{64b}'..='\u{65f}' | '\u{670}' => {}
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'ø' => out.push('o'),
            'đ' | 'ð' => out.push('d'),
            'ł' => out.push('l'),
            'ı' => out.push('i'),
            'ς' => out.push('σ'),
            'ァ'..='ヶ' => out.extend(char::from_u32(u32::from(c) - 0x60)),
            c if c.is_alphanumeric() => out.push(c),
            // Marks that sit on a letter, such as Thai tones. Dropped, because a space would cut the word in two.
            c if unicode_normalization::char::is_combining_mark(c) || c == '\'' || c == '’' => {}
            _ if out.ends_with(' ') || out.is_empty() => {}
            _ => out.push(' '),
        }
    }
    out.truncate(out.trim_end().len());
    // Two marks that had something between them may now sit side by side, and those have an order of their own.
    out.nfkd().collect()
}

/// The same, for text that has no letters in it. An emoji is itself however it asks to be drawn, and `…` is three dots.
pub(crate) fn marks(text: &str) -> String {
    text.nfkc().filter(|c| !matches!(c, '\u{fe0e}' | '\u{fe0f}')).collect::<String>().trim().into()
}

/// The same name whichever computer wrote it down. Some keep an accent beside its letter, and some keep them as one.
pub(crate) fn plain(name: &str) -> String {
    name.nfc().collect::<String>().trim().to_lowercase().nfc().collect()
}

/// Every run of up to three letters. A letter alone counts only where it can be a whole word, as in Chinese.
fn runs(text: &str, least: usize) -> BTreeSet<String> {
    let letters: Vec<char> = text.chars().collect();
    let run = |n: usize| letters.windows(n).map(|w| w.iter().collect::<String>());
    let ones = letters.iter().filter(|c| !c.is_ascii()).map(char::to_string);
    let mut out: BTreeSet<String> = if least < 2 { ones.collect() } else { BTreeSet::new() };
    out.extend(run(2).chain(run(3)));
    out
}
/// What a folded name is filed under. The spaces at the ends mark where words begin and stop.
pub(crate) fn pieces(name: &str) -> BTreeSet<String> {
    runs(&format!(" {name} "), 1)
}
/// The pieces a name must have if it holds every one of these words, whole or in part.
pub(crate) fn needed(asked: &str) -> BTreeSet<String> {
    let piece = |word: &str| -> BTreeSet<String> {
        let letters: Vec<char> = word.chars().collect();
        match letters.as_slice() {
            [c] if c.is_ascii() => [format!(" {c}")].into(),
            [_] | [_, _] => [word.to_string()].into(),
            more => more.windows(3).map(|w| w.iter().collect()).collect(),
        }
    };
    asked.split(' ').filter(|w| !w.is_empty()).flat_map(piece).collect()
}

/// How well a name fits what was typed. More is better.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Fit {
    /// Only close. Out of a thousand, how much of it is the same.
    Close(usize),
    /// A search spelling, after every match in a name the reader actually sees.
    Latin(u8),
    /// Every word is in there somewhere.
    Inside,
    /// Every word begins a word of the name.
    Words,
    /// The name begins with it.
    Begins,
    /// It's the whole name.
    Whole,
}
/// Both have to be folded already.
pub(crate) fn fit(asked: &str, name: &str) -> Option<Fit> {
    let mut words = asked.split(' ').filter(|w| !w.is_empty()).peekable();
    words.peek()?;
    if asked == name {
        Some(Fit::Whole)
    } else if name.starts_with(asked) {
        Some(Fit::Begins)
    } else if words.clone().all(|w| name.split(' ').any(|n| n.starts_with(w))) {
        Some(Fit::Words)
    } else {
        // One plain letter in the middle of a word says nothing.
        words
            .all(|w| name.contains(w) && (w.len() > 1 || name.split(' ').any(|n| n.starts_with(w))))
            .then_some(Fit::Inside)
    }
}
/// Avoid adding reading guesses for a number or a single initial.
pub(crate) fn eligible(asked: &str) -> bool {
    asked.is_ascii() && asked.bytes().filter(u8::is_ascii_alphabetic).take(2).count() == 2
}

pub(crate) fn reading(asked: &str, shown: &str) -> Option<Fit> {
    if !eligible(asked) {
        return None;
    }
    Some(Fit::Latin(match fit(asked, &latin(shown)?)? {
        Fit::Whole => 4,
        Fit::Begins => 3,
        Fit::Words => 2,
        _ => 1,
    }))
}

/// Compare a name and its optional reading only after direct matches have run out.
pub(crate) fn guess(asked: &str, folded: &str, shown: &str) -> Option<Fit> {
    let other = eligible(asked).then(|| latin(shown)).flatten();
    close(asked, folded).max(other.and_then(|text| close(asked, &text)))
}

pub(crate) fn query(words: &str) -> String {
    fold(&words.chars().take(200).collect::<String>())
}

/// How many slips turn one word into another: a letter missing, added, wrong, or swapped with the next one.
fn slips(a: &[char], b: &[char]) -> usize {
    let (mut before, mut last): (Vec<usize>, Vec<usize>) = (Vec::new(), (0..=b.len()).collect());
    for (i, x) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let mut least = (last[j] + usize::from(x != y)).min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && a[i - 1] == *y && *x == b[j - 1] {
                least = least.min(before[j - 1] + 1);
            }
            row.push(least);
        }
        before = std::mem::replace(&mut last, row);
    }
    last.last().copied().unwrap_or(0)
}
/// Out of a thousand, how well each word typed matches some word of the name. Nothing, if any of them matches none.
fn alike(asked: &str, name: &str) -> usize {
    let letters = |text: &str| text.split(' ').map(|w| w.chars().take(40).collect()).collect::<Vec<Vec<char>>>();
    let (asked, name) = (letters(asked), letters(name));
    let word = |w: &Vec<char>| {
        let least = name.iter().map(|n| slips(w, n)).min().unwrap_or(w.len());
        // One slip in a short word, two in a long one. Two letters are too few to say anything.
        let fine = least <= if w.len() > 5 { 2 } else { usize::from(w.len() > 2) };
        fine.then(|| 1000 - least * 1000 / w.len().max(1))
    };
    let scores: Option<Vec<usize>> = asked.iter().map(word).collect();
    scores.map_or(0, |s| s.iter().sum::<usize>() / s.len().max(1))
}
/// For when nothing fits: how near this name is to what was typed.
pub(crate) fn close(asked: &str, name: &str) -> Option<Fit> {
    let words = alike(asked, name);
    let (asked, name) = (runs(&format!(" {asked} "), 2), runs(&format!(" {name} "), 2));
    let share = asked.intersection(&name).count() * 1000 / asked.len().max(1);
    let share = share.max(words);
    (share >= 400).then_some(Fit::Close(share))
}

#[cfg(test)]
mod tests;
