//! What mending found and did.
use super::{keep_free, many};
use crate::{
    R,
    actions::{Answer, Asked},
    repair,
};
use serde_json::json;
use std::{fmt::Write, path::PathBuf};

pub(crate) fn mend(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let done = repair::repair(&shelf, a.home, a.text("from"), keep_free(a), repair::Care::Tell, a.say)?;
    let shown = |p: &PathBuf| p.display().to_string();
    let mut text = match (done.files.len(), done.left.len()) {
        (0, 0) => "Nothing is damaged, as far as the last check knows".into(),
        (n, _) => {
            format!("Mended {}. {} came from somebody else", many(n as u64, "file"), many(done.fetched as u64, "page"))
        }
    };
    for (file, why) in &done.left {
        let is = if done.unread.contains(file) {
            "was mended, but couldn't be read after that"
        } else if done.unsure.contains(file) {
            "may have been replaced"
        } else {
            "wasn't touched"
        };
        write!(text, "\n  ! {} {is}. {why}", file.display())?;
    }
    for note in &done.lost {
        write!(text, "\n  ~ {note} was damaged too, and nobody can say what was in it, so it's left out")?;
    }
    for old in &done.kept {
        write!(
            text,
            "\n  ~ The old file is still here, as {}. Delete it when you're sure you don't need it",
            old.display()
        )?;
    }
    let left = |(file, why): &(PathBuf, String)| json!({ "file": shown(file), "why": why });
    let data = json!({
        "mended": done.files.iter().map(shown).collect::<Vec<_>>(), "pages_fetched": done.fetched,
        "left": done.left.iter().map(left).collect::<Vec<_>>(), "notes_lost": done.lost,
        "kept": done.kept.iter().map(shown).collect::<Vec<_>>()
    });
    Ok(Answer { well: done.left.is_empty(), ..Answer::new(data, text) })
}
