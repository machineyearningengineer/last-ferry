//! A stranger chose this name. What comes out is one ordinary file name and nothing else.
use alloc::{borrow::ToOwned, string::String};

/// The longest name, in bytes. Every common disk allows more, which leaves room for an ending.
pub const LONGEST: usize = 120;

/// Takes out anything that could leave the folder, hide the file, or show its name backwards.
pub fn clean(name: &str) -> String {
    let mut out = String::with_capacity(name.len().min(LONGEST));
    for word in name.split(|c: char| c.is_whitespace() || forbidden(c)).filter(|w| !w.is_empty()) {
        let gap = if out.is_empty() { "" } else { " " };
        let room = LONGEST.saturating_sub(out.len()).saturating_sub(gap.len());
        let kept = word.get(..word.floor_char_boundary(room)).unwrap_or("");
        if kept.is_empty() {
            break;
        }
        out.extend([gap, kept]);
        if kept.len() < word.len() {
            break;
        }
    }
    match out.trim_matches(['.', ' ']) {
        "" => "Untitled".to_owned(),
        plain if device(plain) => {
            let kept = plain.get(..plain.floor_char_boundary(LONGEST - 1)).unwrap_or("");
            ["_", kept.trim_end_matches(['.', ' '])].concat()
        }
        plain => plain.to_owned(),
    }
}
/// Windows still opens a device for these names, whatever comes after the dot.
fn device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_lowercase();
    match stem.as_bytes() {
        [b'c', b'o', b'm', b'0'..=b'9'] | [b'l', b'p', b't', b'0'..=b'9'] => true,
        other => matches!(other, b"con" | b"prn" | b"aux" | b"nul"),
    }
}
fn forbidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
