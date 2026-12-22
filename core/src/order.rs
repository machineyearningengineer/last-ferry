//! Reading order. "Page 2" comes before "page 10".
use alloc::{string::String, vec::Vec};

/// A key whose plain byte order is the reading order, so a sorted index can hand out one screen of a huge shelf.
///
/// The name is cut into runs of digits and runs of everything else. Digits come first, shorter numbers before longer
/// ones, and leading zeros and capitals don't count. The name itself goes on the end, so two names never tie.
pub fn key(name: &str) -> Vec<u8> {
    const END: u8 = 0;
    const DIGITS: u8 = 1;
    const WORDS: u8 = 2;
    let mut out = Vec::with_capacity(name.len().saturating_mul(2).saturating_add(8));
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let numeric = first.is_ascii_digit();
        let cut = rest.find(|c: char| c.is_ascii_digit() != numeric).unwrap_or(rest.len());
        let (run, after) = rest.split_at_checked(cut).unwrap_or((rest, ""));
        if numeric {
            let run = run.trim_start_matches('0');
            out.push(DIGITS);
            out.extend(u32::try_from(run.len()).unwrap_or(u32::MAX).to_be_bytes());
            out.extend(run.bytes());
        } else {
            out.push(WORDS);
            for b in run.chars().flat_map(char::to_lowercase).collect::<String>().bytes() {
                out.push(b);
                if b == END {
                    out.push(u8::MAX); // a zero inside a name can't be mistaken for the end of a run
                }
            }
            out.push(END);
        }
        rest = after;
    }
    out.push(END);
    out.extend(name.bytes());
    out
}
