//! One series as Markdown that any app can show.
use super::{Book, Chapter, drawing, files::SEAL};
use crate::reading::notes::Body;
use serde_json::json;

/// Words somebody else wrote, such as a title. They can't become a link, a picture or a heading.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        for c in word.chars().filter(|c| !c.is_control()) {
            if "\\`*_[]<>#|~$&=%^!".contains(c) || out.is_empty() && "-+".contains(c) {
                out.push('\\');
            }
            // A number and a dot at the start would be a list.
            if c == '.' && !out.is_empty() && out.bytes().all(|b| b.is_ascii_digit()) {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}
pub(super) fn title(book: &Book) -> String {
    format!("title: {}", json!(book.title))
}
fn note(body: &Body) -> Vec<String> {
    let mut out = vec![];
    if !body.quote.is_empty() {
        out.push(format!("> {}", plain(&body.quote)));
    } else if !body.boxes.is_empty() {
        out.push("A highlight.".into());
    }
    if !body.note.is_empty() {
        out.push(body.note.clone());
    }
    out
}
fn chapter(book: &Book, chapter: &Chapter) -> Vec<String> {
    let mut out = vec![];
    let link = |says: String, to: Option<String>| to.map_or(says.clone(), |to| format!("[{says}]({to})"));
    // A book on its own is already named at the top.
    if chapter.label != book.title || book.chapters.len() > 1 {
        out.push(format!("## {}", link(plain(&chapter.label), chapter.link.clone())));
    }
    if chapter.star {
        out.push("Starred.".into());
    }
    for (n, page) in &chapter.pages {
        let to = chapter.link.as_ref().zip(page.print).map(|(link, print)| format!("{link}?page={print}"));
        out.push(format!("### {}", link(format!("Page {n}"), to)));
        if page.star {
            out.push("Starred.".into());
        }
        out.extend(page.notes.iter().flat_map(note));
        out.extend(page.drawing.iter().map(|name| format!("![Drawing on page {n}]({})", drawing::link(name))));
    }
    out
}
pub(super) fn write(book: &Book) -> String {
    let top = format!("---\n{SEAL}\n{}\n---", title(book));
    let mut all = vec![top, format!("# {}", plain(&book.title))];
    all.extend(book.chapters.iter().flat_map(|one| chapter(book, one)));
    all.join("\n\n") + "\n"
}
