//! What you drew on one page, as a picture any app can show. The page itself isn't in it, because the comic isn't yours to copy.
use super::{
    Book, Chapter, Page,
    files::{SEAL, Want, safe},
};
use ferry_core::{Print, picture::Size};
use std::fmt::Write;

/// Beside the Markdown, so its links work wherever the folder goes.
pub(super) const PLACE: &str = "Drawings";

fn id(chapter: &Chapter, page: u32) -> String {
    let about = [chapter.about.as_slice(), &page.to_be_bytes()].concat();
    Print::of(&about).to_string().chars().take(16).collect()
}
fn words(text: &str) -> String {
    text.replace(char::is_control, " ").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
/// Everything drawn on one page. Nothing, if there's no line on it.
pub(super) fn of(book: &Book, chapter: &Chapter, n: u32, page: &Page) -> Option<Want> {
    let mut lines = page.notes.iter().filter(|body| !body.line.is_empty()).peekable();
    lines.peek()?;
    // A page that isn't here gets the shape of an ordinary one.
    let Size { wide, tall } = page.size.unwrap_or(Size { wide: 1000, tall: 1467 });
    let on = |out_of: u32, n: u16| f64::from(out_of) * f64::from(n) / 10_000.0;
    let of = if chapter.label == book.title { String::new() } else { format!(", {}", chapter.label) };
    let name = format!("{}{of}, page {n}", book.title);
    let mut text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {wide} {tall}\" width=\"{wide}\" height=\"{tall}\">\n<!-- {SEAL} -->\n\
         <title>{}</title>\n<rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\n",
        words(&name)
    );
    for body in lines {
        let mut path = String::new();
        for [x, y] in &body.line {
            let _ = write!(path, "{}{:.1} {:.1}", if path.is_empty() { "M" } else { " L" }, on(wide, *x), on(tall, *y));
        }
        // One dot is a line that goes nowhere.
        if body.line.len() == 1 {
            path += " h0.01";
        }
        let pen = on(wide, body.pen.unwrap_or(40));
        let _ = writeln!(
            text,
            "<path d=\"{path}\" fill=\"none\" stroke=\"#ff801e\" stroke-width=\"{pen:.1}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
        );
    }
    text += "</svg>\n";
    Some(Want { id: id(chapter, n), title: String::new(), name: safe(&name), text })
}
/// Where it is, for a link. Only letters, digits and a few marks can't be misread there.
pub(super) fn link(name: &str) -> String {
    let mut out = format!("{PLACE}/");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.,".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
