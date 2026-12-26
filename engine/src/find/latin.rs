//! Extra search spellings. Work from the original, since folding removes voicing marks from kana.
use super::fold;
use deunicode::deunicode_char;
use unicode_normalization::UnicodeNormalization;

/// No language or dictionary is inferred. Han uses the table's Mandarin readings, even in a Japanese title.
pub(crate) fn latin(name: &str) -> Option<String> {
    if name.is_ascii() {
        return None;
    }
    let mut changed = false;
    let mut out = String::new();
    let mut chars = name.nfkc().peekable();
    while let Some(c) = chars.next() {
        match c {
            'ぁ'..='ゖ' | 'ァ'..='ヶ' => {
                let hira = |c: char| match c {
                    'ァ'..='ヶ' => char::from_u32(u32::from(c) - 0x60).unwrap_or(c),
                    _ => c,
                };
                let next = chars.peek().copied().map(hira);
                let c = hira(c);
                if c == 'っ' {
                    if let Some(start) = next.and_then(|n| kana(n).chars().next()).filter(|b| "kstpc".contains(*b)) {
                        out.push(if start == 'c' { 't' } else { start });
                    }
                } else if let Some(vowel @ ('ゃ' | 'ゅ' | 'ょ')) = next
                    && let Some(base) = kana(c).strip_suffix('i').filter(|b| !b.is_empty())
                {
                    out.push_str(base);
                    if !matches!(base, "sh" | "ch" | "j") {
                        out.push('y');
                    }
                    out.push(match vowel {
                        'ゃ' => 'a',
                        'ゅ' => 'u',
                        _ => 'o',
                    });
                    chars.next();
                } else {
                    out.push_str(kana(c));
                }
            }
            'ー' => continue,
            '가'..='힣' => hangul(&mut out, c),
            'Α'..='Ͽ' | 'Ѐ'..='ԯ' | '㐀'..='䶿' | '一'..='鿿' => {
                out.push_str(deunicode_char(c).map(str::trim_end).unwrap_or(" "));
            }
            _ => {
                out.push(c);
                continue;
            }
        }
        changed = true;
    }
    let other = changed.then(|| fold(&out))?;
    (!other.is_empty() && other.is_ascii()).then_some(other)
}

fn kana(c: char) -> &'static str {
    match c {
        'し' => "shi",
        'ち' => "chi",
        'つ' => "tsu",
        'ふ' => "fu",
        'じ' | 'ぢ' => "ji",
        'づ' => "zu",
        _ => deunicode_char(c).unwrap_or(" "),
    }
}

// A syllable's initial, vowel and final in Unicode order. No guesses about sound changes between syllables.
fn hangul(out: &mut String, c: char) {
    let n = (u32::from(c) - u32::from('가')) as usize;
    let initial = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
    let vowel = [
        "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu",
        "eu", "ui", "i",
    ];
    let end = [
        "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "p", "l", "l", "p", "l", "m", "p", "p", "t", "t", "ng",
        "t", "t", "k", "t", "p", "t",
    ];
    out.extend([initial[n / 588], vowel[n / 28 % 21], end[n % 28]]);
}
