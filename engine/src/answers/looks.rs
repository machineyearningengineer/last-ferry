//! What a look at the folder found, and what a check did.
use super::{how, many, now};
use crate::{
    R,
    actions::{Answer, Asked},
    gone,
    scan::{self, Look, Report},
    shelf::Shelf,
    sign, size,
};
use serde_json::{Value, json};
use std::{fmt::Write, path::PathBuf};

/// How the shelf is, and what this look or check read to find it.
pub(super) fn found(shelf: &Shelf, r: &Report) -> R<(Value, String)> {
    let (mut data, mut text) = how(shelf)?;
    let secs = r.took.as_secs_f64();
    write!(text, "\nRead {} of {} in {secs:.2} s", r.read, many(r.files as u64, "file"))?;
    if r.bytes > 50_000_000 {
        write!(text, ", {}/s with {}", size((r.bytes as f64 / secs) as u64), many(r.hands as u64, "hand"))?;
    }
    if r.later > 0 {
        let later = many(r.later as u64, "file");
        write!(text, "\nSkipped {later} this version can't read yet: RAR, 7z, PDF or EPUB")?;
    }
    data["files"] = r.files.into();
    data["files_read"] = r.read.into();
    data["files_skipped"] = r.later.into();
    Ok((data, text))
}
fn hands(a: &Asked) -> Option<usize> {
    a.number("hands").and_then(|n| usize::try_from(n).ok())
}

pub(crate) fn look(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let again = a.yes("again");
    if !again {
        scan::plugged(&shelf)?;
    }
    gone::settle(&shelf)?;
    let r = scan::scan(&shelf, if again { Look::Again } else { Look::New }, hands(a))?;
    // Signed now, so every work has a name that `pages` understands, whether or not it's ever shared.
    let note = a.text("note").filter(|note| !note.trim().is_empty());
    let noted = sign::noted(&shelf, a.home, note)?;
    let (mut data, mut text) = found(&shelf, &r)?;
    if note.is_some() {
        data["noted"] = noted.into();
        text += &match noted {
            0 => "\nNobody gets that note, because no chapter you signed before has changed since the last look".into(),
            n => format!("\nWhoever read {} before gets that note", many(n, "fixed chapter")),
        };
    }
    if r.missed > 0 {
        let missed = many(r.missed as u64, "file");
        write!(text, "\n{missed} couldn't be read now, so your shelf still says what was there before")?;
    }
    data["missed"] = r.missed.into();
    Ok(Answer::new(data, text))
}

pub(crate) fn check(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    scan::plugged(&shelf)?;
    checked(&shelf, &scan::scan(&shelf, Look::Check, hands(a))?)
}
pub(crate) fn checked(shelf: &Shelf, r: &Report) -> R<Answer> {
    let (mut data, mut text) = found(shelf, r)?;
    let short = |p: &PathBuf| p.strip_prefix(&shelf.root).unwrap_or(p).display().to_string();
    if r.gone > 0 {
        write!(text, "\n{} gone since last time", many(r.gone as u64, "file"))?;
    }
    for p in &r.edited {
        write!(text, "\n  ~ {}: edited since last time", short(p))?;
    }
    if r.missed > 0 {
        let missed = many(r.missed as u64, "file");
        write!(text, "\n{missed} went unread during the check. Run `ferry check` again")?;
    } else {
        shelf.set("checked", &now().to_string())?;
        data["last_check"] = now().into();
    }
    let well = r.damaged.is_empty() && r.missed == 0;
    if well {
        text += "\nEvery page is what it was";
    }
    data["gone"] = r.gone.into();
    data["missed"] = r.missed.into();
    data["edited"] = r.edited.iter().map(short).collect();
    data["damaged"] = r.damaged.iter().map(|(p, pages)| json!({ "file": short(p), "pages": pages })).collect();
    Ok(Answer { well, ..Answer::new(data, text) })
}
