//! A link as a picture that a phone can read off the screen.
use qrcodegen::{QrCode, QrCodeEcc};

/// Black on white whatever the terminal's colours are, with the empty edge that cameras look for. Each letter is two
/// squares, one above the other.
pub(crate) fn drawn(link: &str) -> Option<String> {
    const EDGE: i32 = 3;
    let code = QrCode::encode_text(link, QrCodeEcc::Low).ok()?;
    let all = || -EDGE..code.size() + EDGE;
    let row = |y: i32| -> String {
        let square = |x| match (code.get_module(x, y), code.get_module(x, y + 1)) {
            (true, true) => '█',
            (true, false) => '▀',
            (false, true) => '▄',
            (false, false) => ' ',
        };
        format!("\x1b[30;107m{}\x1b[0m\n", all().map(square).collect::<String>())
    };
    Some(all().step_by(2).map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pairing_link_fits_an_ordinary_terminal() {
        let link = format!("ferry://192.168.100.200:65535/?pair={}#{}", "a".repeat(64), "k".repeat(43));
        let drawn = drawn(&link).unwrap_or_default();
        let wide = drawn.lines().next().map_or(0, |l| l.chars().filter(|c| " █▀▄".contains(*c)).count());
        assert!((40..=60).contains(&wide) && drawn.lines().count() <= 30, "{wide} by {}", drawn.lines().count());
    }
}
