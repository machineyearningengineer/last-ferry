//! Names and words without anything hidden in them, so nobody can look like somebody else or turn a line round. What was
//! signed stays as it is, and only what's shown is cleaned.
use crate::R;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const HIDES: &str =
    "There's something in that nobody can see, or too many marks on one letter. Type it again instead of pasting it";
const WITH: char = '\u{200d}';
const WITHOUT: char = '\u{200c}';
/// What comes after a black flag to make the ones of England, Scotland and Wales.
const FLAGS: [[char; 6]; 3] = [
    ['\u{e0067}', '\u{e0062}', '\u{e0065}', '\u{e006e}', '\u{e0067}', '\u{e007f}'],
    ['\u{e0067}', '\u{e0062}', '\u{e0073}', '\u{e0063}', '\u{e0074}', '\u{e007f}'],
    ['\u{e0067}', '\u{e0062}', '\u{e0077}', '\u{e006c}', '\u{e0073}', '\u{e007f}'],
];

/// What somebody said, as it's shown.
pub(crate) fn words(said: &str) -> String {
    seen(said, false)
}
/// Somebody else's words in one line.
pub(crate) fn straight(said: &str) -> String {
    words(said).chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}
/// A name, as it's shown. Two that look the same because of something hidden come out the same.
pub(crate) fn name(said: &str) -> String {
    let said: String = seen(said, true).nfc().collect();
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Something new, if there's nothing hidden in it.
pub(crate) fn typed(said: &str) -> R<&str> {
    if words(said) == said { Ok(said) } else { Err(HIDES.into()) }
}

fn seen(said: &str, name: bool) -> String {
    let spaced = |c| if matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c };
    let (said, mut all, mut flag) = (said.chars().map(spaced).collect::<Vec<_>>(), vec![], 0);
    for (n, c) in said.iter().copied().enumerate() {
        if flag > 0 || !(hidden(c) || name && (c.is_control() || c == '\u{2800}')) {
            all.push(c);
        }
        let rest = said.get(n + 1..).unwrap_or_default();
        let starts = c == '🏴' && FLAGS.iter().any(|one| rest.starts_with(one));
        flag = if starts { 6 } else { usize::saturating_sub(flag, 1) };
    }
    let (mut out, mut marks) = (Vec::with_capacity(all.len()), 0);
    for (n, c) in all.iter().copied().enumerate() {
        let next = all.get(n + 1).copied();
        let fine = match c {
            WITH | WITHOUT => joins(c, &out, next, name),
            _ if picks(c) => picked(c, out.last().copied(), next, name),
            _ if is_combining_mark(c) => {
                marks += 1;
                // Some scripts build one letter out of many marks. These never need more than a few.
                let few = matches!(c, '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}' | '\u{1ab0}'..='\u{1aff}'
                    | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}');
                marks <= if few { 4 } else { 8 }
            }
            _ => {
                marks = 0;
                true
            }
        };
        if fine {
            out.push(c);
        }
    }
    out.into_iter().collect()
}
/// Never seen, or turns the words round.
fn hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}'
        | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
        | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e00ff}' | '\u{e01f0}'..='\u{e0fff}')
}
/// Whether a joiner does something here: inside an emoji, or in a script that needs them. In a name it also has to change
/// how the letters look, or two names could differ by something nobody sees.
fn joins(c: char, before: &[char], next: Option<char>, name: bool) -> bool {
    let letter = before.iter().rev().copied().find(|c| !is_combining_mark(*c) && !tone(*c));
    let (Some(last), Some(letter)) = (before.last().copied(), letter) else { return false };
    if c == WITH && emoji(letter) && next.is_some_and(emoji) {
        return true;
    }
    let indic = |c| matches!(c, '\u{900}'..='\u{dff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}');
    if matches!(last, WITH | WITHOUT) {
        return false;
    }
    if !name {
        let needs = |c| indic(c) || matches!(c, '\u{600}'..='\u{8ff}' | '\u{1800}'..='\u{18af}');
        // An ending can also follow a Latin word or a quote.
        return needs(letter) || c == WITHOUT && next.is_some_and(needs);
    }
    let cut = |c| {
        matches!(
            c,
            '\u{94d}'
                | '\u{9cd}'
                | '\u{a4d}'
                | '\u{acd}'
                | '\u{b4d}'
                | '\u{bcd}'
                | '\u{c4d}'
                | '\u{ccd}'
                | '\u{d4d}'
                | '\u{dca}'
                | '\u{1039}'
                | '\u{17d2}'
        )
    };
    let follows = next.is_some_and(|next| indic(next) && !is_combining_mark(next));
    match c {
        _ if cut(last) => follows || c == WITH && last == '\u{d4d}',
        WITH => indic(letter) && next.is_some_and(cut),
        _ => arabic(letter) && !ends(letter) && next.is_some_and(arabic),
    }
}
/// An Arabic letter that joins the one before it.
fn arabic(c: char) -> bool {
    matches!(c, '\u{622}'..='\u{64a}' | '\u{66e}' | '\u{66f}' | '\u{671}'..='\u{673}' | '\u{675}'..='\u{6d3}'
        | '\u{6d5}' | '\u{6ee}' | '\u{6ef}' | '\u{6fa}'..='\u{6fc}' | '\u{6ff}')
}
/// One that never joins the next, so cutting them apart changes nothing.
fn ends(c: char) -> bool {
    matches!(c, '\u{622}'..='\u{625}' | '\u{627}' | '\u{629}' | '\u{62f}'..='\u{632}' | '\u{648}'
        | '\u{671}'..='\u{677}' | '\u{688}'..='\u{699}' | '\u{6c0}' | '\u{6c3}'..='\u{6cb}' | '\u{6cd}' | '\u{6cf}'
        | '\u{6d2}'..='\u{6d5}' | '\u{6ee}' | '\u{6ef}')
}
/// Picks how the character before it is drawn.
fn picks(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}' | '\u{180b}'..='\u{180d}' | '\u{180f}')
}
fn picked(c: char, last: Option<char>, next: Option<char>, name: bool) -> bool {
    let Some(last) = last else { return false };
    match c {
        '\u{fe0e}' | '\u{fe0f}' => {
            let key = matches!(last, '0'..='9' | '#' | '*') && next == Some('\u{20e3}');
            // The newer ones are always drawn in colour, so it changes nothing there.
            key || emoji(last) && !(name && (c == '\u{fe0e}' || last >= '\u{1f000}'))
        }
        '\u{180b}'..='\u{180f}' => !name && matches!(last, '\u{1820}'..='\u{18aa}'),
        _ => !name && matches!(last, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}'),
    }
}
fn tone(c: char) -> bool {
    matches!(c, '\u{1f3fb}'..='\u{1f3ff}')
}
fn emoji(c: char) -> bool {
    !tone(c)
        && matches!(c, '\u{a9}' | '\u{ae}' | '\u{203c}' | '\u{2049}' | '\u{2122}' | '\u{2139}' | '\u{2190}'..='\u{21ff}'
            | '\u{2300}'..='\u{23ff}' | '\u{24c2}' | '\u{25a0}'..='\u{27bf}' | '\u{2934}' | '\u{2935}'
            | '\u{2b00}'..='\u{2bff}' | '\u{3030}' | '\u{303d}' | '\u{3297}' | '\u{3299}' | '\u{1f000}'..='\u{1faff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_hidden_gets_into_new_words_or_shows_in_old_ones() {
        for c in "\u{61c}\u{200b}\u{200e}\u{200f}\u{202a}\u{202e}\u{2060}\u{2066}\u{2069}\u{feff}\u{3164}\u{115f}\u{1160}\u{ffa0}\u{180e}\u{ad}\u{34f}\u{e0041}\u{e007f}\u{200c}\u{200d}\u{fe0f}\u{e0100}".chars() {
            let odd = format!("Be{c}n");
            assert!(typed(&odd).is_err(), "{}", c.escape_unicode());
            assert_eq!((words(&odd), name(&odd)), ("Ben".into(), "Ben".into()), "{}", c.escape_unicode());
        }
        assert_eq!(words("one\u{2028}two\u{2029}"), "one two ");
        // Only three flags are made of these.
        for odd in [
            "🏴\u{e0075}\u{e0073}\u{e0063}\u{e0061}\u{e007f}",
            "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}",
            "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e0041}\u{e007f}",
        ] {
            assert!(typed(odd).is_err() && name(odd) == "🏴", "{}", odd.escape_unicode());
        }
        assert!(typed("🏳\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}").is_err());
        let tall = format!("Be{}n", "\u{301}".repeat(30));
        assert!(typed(&tall).is_err());
        assert_eq!(words(&tall).chars().count(), 7);
        assert_eq!(name("\u{200b}\u{2800}\u{3164}"), "");
    }
    #[test]
    fn real_writing_stays_as_it_is() {
        for said in [
            "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f} 🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f} 🏴\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
            "می‌خواهم کتاب‌ها را بخوانم",
            "کار‌ها",
            "PDF‌ها «کتاب»‌ها",
            "क्‍ष और क्‌ष",
            "র‍্যাব",
            "ශ්‍රී ලංකා",
            "അവന്‍",
            "👩‍💻 👨‍👩‍👧‍👦 🏳️‍🌈 ❤️‍🔥 🧑🏽‍⚕️ 👁️‍🗨️ ☀️ 1️⃣ ✌🏽",
            "葛\u{e0100}城市 と 辻\u{fe00}",
            "Việt Nam e\u{302}\u{301} שָׁלוֹם لُغَةٌ",
            "བསྒྲུབས་ မြွှေး",
            "“Look,” they said… 50\u{a0}% – naïve?",
        ] {
            assert_eq!(typed(said).unwrap(), said);
        }
    }
    #[test]
    fn two_names_that_look_the_same_are_the_same() {
        for (one, two) in [
            ("José", "Jose\u{301}"),
            ("Ben B", "Ben\u{a0} B "),
            ("دارا", "دا\u{200c}را"),
            ("राम", "राम\u{200d}"),
            ("🌙", "🌙\u{fe0f}"),
            ("葛城", "葛\u{e0100}城"),
        ] {
            assert_eq!(name(one), name(two));
        }
        for said in ["می‌خواهم", "ක්‍ෂ", "Ann 👩‍💻", "Dawn ☀️", "അവന്‍"] {
            assert_eq!(name(said), said);
        }
    }
}
