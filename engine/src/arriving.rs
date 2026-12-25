//! What's on its way from somebody else: asking for it, watching it and pausing it.
use crate::{
    R,
    actions::{Answer, Asked},
    answers::{keep_free, many, most},
    chapter,
    coming::{self, Note},
    copy::{Copier, Done},
    devices,
    shelf::Shelf,
    size,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, fs};

/// How many unreadable chapters to name.
const SOME: usize = 5;

fn copied(done: &Done, left: usize) -> Value {
    let unreadable: Vec<_> = done.unreadable.iter().map(|o| json!({ "title": o.title, "why": o.why })).collect();
    json!({
        "from": done.name, "queued": done.queued, "copied": done.copied, "already_had": done.had, "removed": done.gone, "coming": done.coming, "unreadable": unreadable,
        "bytes_fetched": done.fetched, "bytes_reused": done.reused, "left": left
    })
}
/// Says which chapters were left out because they can't be read. A long list is cut short.
fn unreadable(text: &mut String, done: &Done) -> R<()> {
    let all = &done.unreadable;
    if !all.is_empty() {
        write!(text, "\n{} couldn't be read, so the rest came without", many(all.len() as u64, "work"))?;
    }
    all.iter().take(SOME).try_for_each(|odd| write!(text, "\n  {}: {}", odd.title, odd.why))?;
    if let Some(more @ 1..) = all.len().checked_sub(SOME) {
        write!(text, "\n  and {more} more")?;
    }
    Ok(())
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
    let link = a.text("link").ok_or("Copy what? It needs a link")?;
    devices::hear_first(&shelf, a.home, link)?;
    if a.yes("opened") {
        copier.follow(link, &mut done)?;
        let mut text = format!(
            "{} more listed from {}. Each one comes when you open it",
            many(done.queued as u64, "work"),
            done.name
        );
        unreadable(&mut text, &done)?;
        return Ok(Answer::new(copied(&done, coming::all(&shelf)?.len()), text));
    }
    copier.queue(link, &mut done)?;
    if a.yes("later") {
        let mut text =
            format!("{} to copy from {}. `ferry resume` starts", many(done.queued as u64, "work"), done.name);
        unreadable(&mut text, &done)?;
        return Ok(Answer::new(copied(&done, coming::all(&shelf)?.len()), text));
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
    if done.gone > 0 {
        write!(text, ". {} left out, because you removed them", many(done.gone as u64, "work"))?;
    }
    unreadable(&mut text, &done)?;
    let left = coming::all(&shelf)?.len();
    paused(&mut text, left)?;
    Ok(Answer::new(copied(&done, left), text))
}
pub(crate) fn resume(a: &Asked) -> R<Answer> {
    let (shelf, mut done) = (a.shelf()?, Done::default());
    let woken = a.text("id").map(|id| coming::wake(&shelf, id, a.number("ahead"))).transpose()?;
    let waiting = coming::hold(&shelf, a.text("id"), true)?.max(woken.unwrap_or(0));
    if waiting == 0 {
        return Ok(Answer::new(copied(&done, 0), "Nothing is waiting".into()));
    }
    if a.yes("later") {
        let text = format!("{} ready to carry on", many(waiting as u64, "work"));
        return Ok(Answer::new(copied(&done, coming::all(&shelf)?.len()), text));
    }
    Copier { shelf: &shelf, home: a.home, keep: keep_free(a), say: a.say }.carry_on(&mut done)?;
    let (left, mut text) = (coming::all(&shelf)?.len(), many(done.copied as u64, "work"));
    write!(text, " finished. {} fetched, {} already here", size(done.fetched), size(done.reused))?;
    paused(&mut text, left)?;
    Ok(Answer::new(copied(&done, left), text))
}
pub(crate) fn hold(a: &Asked) -> R<Answer> {
    let n = coming::hold(&a.shelf()?, a.text("id"), false)?;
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
    coming::hold(&shelf, Some(id), false)?;
    let mine: Vec<Note> = coming::all(&shelf)?.into_iter().filter(|n| n.is(id)).collect();
    let change = shelf.begin()?;
    mine.iter().try_for_each(|note| coming::drop(&shelf, note))?;
    change.commit()?;
    coming::tidy(&shelf)?;
    let text = format!("{} won't be copied. Finished ones are still yours", many(mine.len() as u64, "work"));
    Ok(Answer::new(json!({ "forgotten": mine.len() }), text))
}
pub(crate) fn coming(a: &Asked) -> R<Answer> {
    let rows = groups(&a.shelf()?, most(a))?;
    let mut text = String::new();
    for r in &rows {
        let series = r["series"].as_str().map(|s| format!("{s}, ")).unwrap_or_default();
        let paused = if r["paused"] == true { ", paused" } else { "" };
        write!(text, "{series}{}: {} of {} pages{paused}", r["label"].as_str().unwrap_or(""), r["have"], r["pages"])?;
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

/// One cover on its way: the chapter that's arriving now, and how many of its series come after it.
fn groups(shelf: &Shelf, most: usize) -> R<Vec<Value>> {
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let mut firsts: Vec<Note> = vec![];
    for n in coming::all(shelf)? {
        let waiting = groups.entry(n.group()).or_default();
        *waiting += 1;
        if *waiting == 1 {
            firsts.push(n);
        }
    }
    let row = |n: Note| {
        let (_, list) = n.list(&shelf.root)?;
        let have = coming::have(shelf, list.files.iter().map(|p| p.print))?;
        let series = shelf.work_of(&n.release)?.map(|w| shelf.series_of(w.id)).transpose()?.flatten();
        let cover = series.as_ref().and_then(|s| s.cover).filter(|p| coming::shows(shelf, p));
        let cover = cover.or_else(|| {
            let mut all = list.files.iter().enumerate();
            all.find(|(_, p)| p.kind.picture().is_some()).filter(|(n, _)| have.has(*n)).map(|(_, p)| p.print)
        });
        let after = groups.get(&n.group()).map_or(0, |n| n - 1);
        let label = n.series.as_deref().map(|s| chapter::read(&n.title, Some(s), None).label);
        Ok(json!({
            "id": n.group(), "series": n.series, "title": n.title, "label": label.as_ref().unwrap_or(&n.title),
            "release": n.release.to_string(), "after": after,
            "cover": cover.map(|p| p.to_string()), "here": series.as_ref().map_or(0, |s| s.saved),
            "chapters": series.as_ref().map_or(1, |s| s.chapters), "read": series.map_or(0, |s| s.done),
            "stuck": n.why(&shelf.root),
            "have": have.count(), "pages": list.files.len(), "paused": n.held(&shelf.root)
        }))
    };
    firsts.into_iter().take(most).map(row).collect()
}
