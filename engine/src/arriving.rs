//! What's on its way from somebody else: asking for it, watching it and pausing it.
use crate::{
    R,
    actions::{Answer, Asked},
    answers::{hex, keep_free, many, most},
    chapter,
    coming::{self, Note},
    copy::{Copier, Done, Exact},
    keeping, known,
    portable::Portable,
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
        "from": done.name, "fallback_used":done.fallback_used, "queued": done.queued, "copied": done.copied, "already_had": done.had, "removed": done.gone, "coming": done.coming, "unreadable": unreadable, "private": done.private.len(),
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
/// Nobody starts sharing somebody else's book without choosing to, so this says how.
fn private(text: &mut String, done: &Done) -> R<()> {
    let Some(first) = done.private.first() else { return Ok(()) };
    let (which, one) = match done.private.len() {
        1 => (first.clone(), "To help it last, share it with"),
        n => (format!("{n} new series"), "To help one last, share it with"),
    };
    let id = hex(format!("{first}/").as_bytes());
    Ok(write!(text, "\nOnly you can see {which}. {one} `ferry private {id} --off`")?)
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
    let via = a.text("via");
    let fallback = a.text("fallback");
    let portable = if link.starts_with("ferry://") || link.starts_with("http://") {
        if via.is_some() {
            return Err("Use --via only with a portable Ferry link".into());
        }
        None
    } else {
        Some(Portable::read(link).ok_or("Use a shelf link, invitation or portable Ferry link")?)
    };
    let exact = portable.and_then(Exact::from);
    let result = |done: &Done, mut text: String| -> R<Answer> {
        let mut data = copied(done, coming::all(&shelf)?.len());
        if let Some(target) = exact {
            data["release"] = json!(target.release);
            data["page"] = json!(done.page);
            write!(text, "\nRelease {}", target.release)?;
            if let Some(page) = done.page {
                write!(text, " · page {page}")?;
            }
        }
        Ok(Answer::new(data, text))
    };
    if let Some(target) = exact {
        if a.yes("opened") {
            return Err("Use --opened only with a whole shelf".into());
        }
        if via.is_none() && fallback.is_none() && copier.local_exact(target, &mut done)? {
            return result(&done, format!("Already here: {}", done.name));
        }
    }
    let mut routes = portable
        .filter(|_| via.is_none())
        .map(|p| known::routes(a.home, p.key, p.release))
        .transpose()?
        .into_iter()
        .flatten();
    let saved;
    let link = if let Some(p) = portable {
        let route = if let Some(v) = via {
            v
        } else {
            saved = routes.next().ok_or("No saved source for this link. Use --via with a shelf link or invitation")?;
            &saved
        };
        if exact.is_none() && crate::copy::link(route)?.by != p.key {
            return Err("That link names another shelf".into());
        }
        route
    } else {
        link
    };
    if let Some(at) = fallback
        && (!link.starts_with(crate::invite::SCHEME)
            || !crate::invite::has_port(at)
            || !ferry_core::http::welcome(at, false)
            || crate::copy::link(link)?.host == at)
    {
        return Err("Use an invitation and a different address and port for the same shelf".into());
    }
    if a.yes("opened") {
        copier.follow(link, fallback, &mut done)?;
        let mut text = format!(
            "{} more listed from {}. Each one comes when you open it",
            many(done.queued as u64, "work"),
            done.name
        );
        unreadable(&mut text, &done)?;
        private(&mut text, &done)?;
        return result(&done, text);
    }
    if let Some(target) = exact {
        copier.exact(link, routes, fallback, target, &mut done)?;
    } else {
        copier.queue(link, fallback, &mut done)?;
    }
    if a.yes("later") {
        let mut text =
            format!("{} to copy from {}. `ferry resume` starts", many(done.queued as u64, "work"), done.name);
        unreadable(&mut text, &done)?;
        private(&mut text, &done)?;
        return result(&done, text);
    }
    copier.carry_selected(&mut done, exact.map(|t| t.release))?;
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
    private(&mut text, &done)?;
    let left = coming::all(&shelf)?.len();
    paused(&mut text, left)?;
    result(&done, text)
}
pub(crate) fn resume(a: &Asked) -> R<Answer> {
    let (shelf, mut done) = (a.shelf()?, Done::default());
    let woken = a.text("id").map(|id| coming::wake(&shelf, id, a.number("ahead"))).transpose()?;
    let waiting = coming::hold(&shelf, a.text("id"), true)?.max(woken.unwrap_or(0));
    let waiting = waiting + keeping::hold(a.home, &shelf, a.text("id"), true)?;
    let left = || -> R<usize> { Ok(coming::all(&shelf)?.len() + keeping::left(a.home, &shelf)?) };
    if waiting == 0 {
        return Ok(Answer::new(copied(&done, 0), "Nothing is waiting".into()));
    }
    if a.yes("later") {
        let text = format!("{} ready to carry on", many(waiting as u64, "work"));
        return Ok(Answer::new(copied(&done, left()?), text));
    }
    let copier = Copier { shelf: &shelf, home: a.home, keep: keep_free(a), say: a.say };
    copier.carry_on(&mut done)?;
    let (kept, mut text) = (keeping::carry_on(&copier, &|| {})?, many(done.copied as u64, "work"));
    write!(text, " finished. {} fetched, {} already here", size(done.fetched), size(done.reused))?;
    if kept > 0 {
        write!(text, ". Kept {} from your servers", many(kept as u64, "comic"))?;
    }
    let (left, why) = (left()?, keeping::troubles(a.home, &shelf)?);
    why.iter().try_for_each(|why| write!(text, "\n  {why}"))?;
    paused(&mut text, left)?;
    let mut data = copied(&done, left);
    data["kept"] = kept.into();
    Ok(Answer { well: why.is_empty(), ..Answer::new(data, text) })
}
pub(crate) fn hold(a: &Asked) -> R<Answer> {
    let (shelf, id) = (a.shelf()?, a.text("id"));
    let n = coming::hold(&shelf, id, false)? + keeping::hold(a.home, &shelf, id, false)?;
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
    let left_out = a.text("of").map_or(Ok(0), |of| keeping::skip(a.home, &shelf, of, id))?;
    let all = mine.len() + keeping::forget(a.home, &shelf, id)? + left_out;
    let text = format!("{} won't be copied. Finished ones are still yours", many(all as u64, "work"));
    Ok(Answer::new(json!({ "forgotten": all }), text))
}
pub(crate) fn coming(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let limit = most(a);
    let mut rows = groups(&shelf, limit)?;
    add_jobs(&mut rows, keeping::rows(a.home, &shelf)?, limit);
    let mut text = String::new();
    for r in &rows {
        let series = r["series"].as_str().map(|s| format!("{s}, ")).unwrap_or_default();
        let paused = if r["paused"] == true { ", paused" } else { "" };
        match r["from"].as_str() {
            Some(from) => {
                write!(text, "{} from {from}: {}{paused}", r["title"].as_str().unwrap_or(""), keeping::how_far(r))?
            }
            None => {
                let label = r["label"].as_str().unwrap_or("");
                write!(text, "{series}{label}: {} of {} pages{paused}", r["have"], r["pages"])?;
            }
        }
        if let Some(n @ 1..) = r["after"].as_u64() {
            write!(text, ", and {n} more after it")?;
        }
        if let Some(why) = r["stuck"].as_str() {
            write!(text, "\n  {}: {why}", if r["over"] == true { "stopped" } else { "waiting" })?;
        }
        for one in keeping::refused(&r["refused"]) {
            write!(text, "\n  not kept: {one}")?;
        }
        writeln!(text, "\n  id {}", r["id"].as_str().unwrap_or(""))?;
    }
    if rows.is_empty() {
        text += "Nothing is arriving";
    }
    let landed = keeping::landed(a.home, &shelf)?;
    Ok(Answer::new(json!({ "coming": rows, "landed": landed }), text.trim_end().into()))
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
            "missing": series.as_ref().map_or(0, |s| s.missing),
            "chapters": series.as_ref().map_or(1, |s| s.chapters), "read": series.map_or(0, |s| s.done),
            "stuck": n.why(&shelf.root),
            "have": have.count(), "pages": list.files.len(), "paused": n.held(&shelf.root)
        }))
    };
    firsts.into_iter().take(most).map(row).collect()
}

fn add_jobs(rows: &mut Vec<Value>, jobs: Vec<Value>, limit: usize) {
    // A server job that disappears from the app can look finished. Keep the newest jobs first.
    rows.truncate(limit.saturating_sub(jobs.len()));
    let skip = jobs.len().saturating_sub(limit);
    rows.extend(jobs.into_iter().skip(skip));
}

#[test]
fn coming_limits_both_kinds_together_and_keeps_recent_jobs() {
    let mut rows = vec![json!("series")];
    add_jobs(&mut rows, vec![json!("old"), json!("new")], 1);
    assert_eq!(rows, [json!("new")]);
    let mut rows = vec![json!("first"), json!("second")];
    add_jobs(&mut rows, vec![json!("job")], 2);
    assert_eq!(rows, [json!("first"), json!("job")]);
}
