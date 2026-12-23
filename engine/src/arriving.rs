//! What's on its way from somebody else: asking for it, watching it, pausing it, and reading it before it's all here.
use crate::{
    R,
    actions::{Answer, Asked},
    answers::{keep_free, many, most},
    coming::{self, Note},
    copy::{Copier, Done},
    reading::laid_out,
    shelf::Shelf,
    size,
};
use ferry_core::{Print, format::Release, picture::Size};
use serde_json::{Value, json};
use std::{fmt::Write, fs};

fn copied(done: &Done, left: usize) -> Value {
    json!({
        "from": done.name, "queued": done.queued, "copied": done.copied, "already_had": done.had,
        "bytes_fetched": done.fetched, "bytes_reused": done.reused, "left": left
    })
}
fn paused(text: &mut String, left: usize) -> R<()> {
    if left > 0 {
        write!(text, "\n{} still to come. `ferry resume` carries on", many(left as u64, "work"))?;
    }
    Ok(())
}

pub(crate) fn copy(a: &Asked) -> R<Answer> {
    fs::create_dir_all(a.folder)?;
    let (shelf, mut done) = (a.shelf()?, Done::default());
    let copier = Copier { shelf: &shelf, home: a.home, keep: keep_free(a), say: a.say };
    copier.queue(a.text("link").ok_or("Copy what? It needs a link")?, &mut done)?;
    if a.yes("later") {
        let text = format!("{} to copy from {}. `ferry resume` starts", many(done.queued as u64, "work"), done.name);
        return Ok(Answer::new(copied(&done, coming::all(&shelf.root).len()), text));
    }
    copier.carry_on(&mut done)?;
    let mut text = format!(
        "Copied {} from {}. {} fetched, {} already here",
        many(done.copied as u64, "work"),
        done.name,
        size(done.fetched),
        size(done.reused)
    );
    if done.had > 0 {
        write!(text, ", and {} you already had", many(done.had as u64, "work"))?;
    }
    let left = coming::all(&shelf.root).len();
    paused(&mut text, left)?;
    Ok(Answer::new(copied(&done, left), text))
}
pub(crate) fn resume(a: &Asked) -> R<Answer> {
    let (shelf, mut done) = (a.shelf()?, Done::default());
    let waiting = coming::hold(&shelf.root, a.text("id"), true)?;
    if waiting == 0 {
        return Ok(Answer::new(copied(&done, 0), "Nothing is waiting".into()));
    }
    if a.yes("later") {
        let text = format!("{} ready to carry on", many(waiting as u64, "work"));
        return Ok(Answer::new(copied(&done, coming::all(&shelf.root).len()), text));
    }
    Copier { shelf: &shelf, home: a.home, keep: keep_free(a), say: a.say }.carry_on(&mut done)?;
    let (left, mut text) = (coming::all(&shelf.root).len(), many(done.copied as u64, "work"));
    write!(text, " finished. {} fetched, {} already here", size(done.fetched), size(done.reused))?;
    paused(&mut text, left)?;
    Ok(Answer::new(copied(&done, left), text))
}
pub(crate) fn hold(a: &Asked) -> R<Answer> {
    let n = coming::hold(&a.shelf()?.root, a.text("id"), false)?;
    let text = if n == 0 {
        "Nothing is arriving".into()
    } else {
        format!("Paused {}. Everything that arrived is kept, and `ferry resume` carries on", many(n as u64, "work"))
    };
    Ok(Answer::new(json!({ "paused": n }), text))
}
pub(crate) fn forget(a: &Asked) -> R<Answer> {
    let (shelf, id) = (a.shelf()?, a.text("id").ok_or("Forget what? It needs an id from `coming`")?);
    // Paused first, so nobody is still putting pages in it.
    coming::hold(&shelf.root, Some(id), false)?;
    let mine: Vec<Note> = coming::all(&shelf.root).into_iter().filter(|n| n.group() == id).collect();
    for note in &mine {
        coming::drop(&shelf.root, note, &note.list(&shelf.root)?.1)?;
    }
    coming::tidy(&shelf.root);
    let text = format!("{} won't be copied. Finished ones are still yours", many(mine.len() as u64, "work"));
    Ok(Answer::new(json!({ "forgotten": mine.len() }), text))
}
pub(crate) fn coming(a: &Asked) -> R<Answer> {
    let rows = coming::groups(&a.shelf()?, most(a))?;
    let mut text = String::new();
    for r in &rows {
        let series = r["series"].as_str().map(|s| format!("{s}, ")).unwrap_or_default();
        let paused = if r["paused"] == true { ", paused" } else { "" };
        write!(text, "{series}{}: {} of {} pages{paused}", r["title"].as_str().unwrap_or(""), r["have"], r["pages"])?;
        if let Some(n @ 1..) = r["after"].as_u64() {
            write!(text, ", and {n} more after it")?;
        }
        if let Some(why) = r["stuck"].as_str() {
            write!(text, "\n  waiting: {why}")?;
        }
        writeln!(text, "\n  id {}", r["id"].as_str().unwrap_or(""))?;
    }
    if rows.is_empty() {
        text += "Nothing is arriving";
    }
    Ok(Answer::new(json!({ "coming": rows }), text.trim_end().into()))
}

fn one(a: &Asked, shelf: &Shelf) -> R<(Note, Release)> {
    let release = a.text("release").and_then(Print::read).ok_or("`release` isn't from the list of works")?;
    let note = coming::find(&shelf.root, &release).ok_or("There's no such work on this shelf")?;
    let list = note.list(&shelf.root)?.1;
    Ok((note, list))
}
/// The same as `pages`, for a chapter that's still arriving. You can read whatever is here.
pub(crate) fn pages(a: &Asked, shelf: &Shelf) -> R<Answer> {
    let (note, list) = one(a, shelf)?;
    let have = coming::have(shelf, list.pages.iter().map(|p| p.print))?;
    let side = |n: Option<u64>, or| n.and_then(|n| u32::try_from(n).ok()).unwrap_or(or);
    let sizes: Vec<Size> =
        list.pages.iter().map(|p| Size { wide: side(p.wide, 1000), tall: side(p.tall, 1467) }).collect();
    let mut data = json!({
        "title": note.title, "label": note.title, "name": "", "date": "", "maker": "", "lang": "", "revision": 1,
        "volume": null, "number": null, "release": note.release.to_string(), "page": note.reading(&shelf.root).map(|n| n + 1), "done": false,
        "series": note.series, "series_id": null, "others": [], "way_chosen": false, "marks": [], "before": null,
        "after": null, "missing": (0..list.pages.len()).filter(|n| !have.has(*n)).map(|n| n + 1).collect::<Vec<_>>()
    });
    laid_out(&mut data, list.pages.iter().map(|p| p.print), &sizes, None, false);
    let text = format!("{}, {} of {} pages here", note.title, have.count(), list.pages.len());
    Ok(Answer::new(data, text))
}
/// Where somebody is in a chapter that's still arriving. Those pages are fetched next.
pub(crate) fn read(a: &Asked, shelf: &Shelf) -> R<Answer> {
    let (note, list) = one(a, shelf)?;
    let page = a.number("page").and_then(|n| usize::try_from(n).ok()).unwrap_or(1).clamp(1, list.pages.len());
    note.read_to(&shelf.root, page - 1)?;
    let data = json!({ "page": page, "pages": list.pages.len(), "done": false });
    Ok(Answer::new(data, format!("Page {page} of {} comes next", note.title)))
}
