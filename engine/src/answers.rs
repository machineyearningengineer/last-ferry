//! What each action finds. Every answer comes in two forms from the same facts.
use crate::{
    R,
    about::Kind,
    actions::{Answer, Asked},
    copy, disk, repair,
    scan::{self, Look, Report},
    share,
    shelf::{Found, Series, Shelf, Total, Work},
    size,
};
use ferry_core::{Print, spread};
use serde_json::{Value, json};
use std::{
    fmt::Write,
    net::{TcpListener, UdpSocket},
    path::PathBuf,
    thread,
    time::SystemTime,
};

fn many(n: u64, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
/// How the shelf is, from the index alone.
pub(crate) fn how(shelf: &Shelf) -> R<(Value, String)> {
    let Total { works, pages, bytes, twice } = shelf.total()?;
    let (troubles, free) = (shelf.troubles()?, disk::free(&shelf.root)?);
    let checked: Option<u64> = shelf.own("checked")?.and_then(|at| at.parse().ok());
    let mut text = format!("{}, {}, {}", many(works, "work"), many(pages, "page"), size(bytes));
    if twice > 0 {
        write!(text, ". {} of that is repeated pages", size(twice))?;
    }
    for (file, why) in &troubles {
        write!(text, "\n  ! {}: {}", file.display(), why.replace('\n', "; "))?;
    }
    let ((people, _), paused) = (share::sending(shelf)?, shelf.own("paused")?.is_some_and(|p| p == "1"));
    let row = |(file, why): &(PathBuf, String)| json!({ "file": file.display().to_string(), "why": why });
    let data = json!({
        "works": works, "pages": pages, "bytes": bytes, "repeated_bytes": twice, "bytes_free": free,
        "last_check": checked, "sending_to": people, "paused": paused, "troubles": troubles.iter().map(row).collect::<Vec<_>>()
    });
    Ok((data, text))
}
pub(crate) fn state(a: &Asked) -> R<Answer> {
    let (data, mut text) = how(&a.shelf()?)?;
    write!(text, "\n{} free", size(data["bytes_free"].as_u64().unwrap_or(0)))?;
    if data["paused"] == true {
        text += "\nSharing is paused. `ferry pause --off` starts it again";
    } else if let Some(n @ 1..) = data["sending_to"].as_u64() {
        write!(text, "\nSending to {n} {}", if n == 1 { "person" } else { "people" })?;
    }
    let days = data["last_check"].as_u64().map(|at| now().saturating_sub(at) / 86_400);
    text += &match days {
        None => "\nNever checked. Run `ferry check`".into(),
        Some(0) => "\nChecked today".into(),
        Some(n) => format!("\nChecked {} ago", many(n, "day")),
    };
    Ok(Answer { well: data["troubles"] == json!([]), ..Answer::new(data, text) })
}
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The same, and what this look or check read to find it.
fn found(shelf: &Shelf, r: &Report) -> R<(Value, String)> {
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
    let r = scan::scan(&shelf, if a.yes("again") { Look::Again } else { Look::New }, hands(a))?;
    // Signed now, so every work has a name that `pages` understands, whether or not it's ever shared.
    share::publish(&shelf, &disk::key(a.home)?, &shelf.own("name")?.unwrap_or("My shelf".into()))?;
    let (data, text) = found(&shelf, &r)?;
    Ok(Answer::new(data, text))
}

pub(crate) fn check(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let r = scan::scan(&shelf, Look::Check, hands(a))?;
    let (mut data, mut text) = found(&shelf, &r)?;
    let short = |p: &PathBuf| p.strip_prefix(&shelf.root).unwrap_or(p).display().to_string();
    if r.gone > 0 {
        write!(text, "\n{} gone since last time", many(r.gone as u64, "file"))?;
    }
    for p in &r.edited {
        write!(text, "\n  ~ {}: edited since last time", short(p))?;
    }
    shelf.set("checked", &now().to_string())?;
    data["last_check"] = now().into();
    let well = r.damaged.is_empty();
    if well {
        text += "\nEvery page is what it was";
    }
    data["gone"] = r.gone.into();
    data["edited"] = r.edited.iter().map(short).collect();
    data["damaged"] = r.damaged.iter().map(|(p, pages)| json!({ "file": short(p), "pages": pages })).collect();
    Ok(Answer { well, ..Answer::new(data, text) })
}

fn most(a: &Asked) -> usize {
    a.number("most").map_or(50, |n| n.clamp(1, 500) as usize)
}
/// Where to carry on from, as it was written in an earlier answer.
fn spot(after: &str) -> R<Vec<u8>> {
    unhex(after).ok_or_else(|| "`after` isn't from an earlier answer".into())
}
/// Where the next screen starts. Nothing, if this one wasn't full.
fn next<T>(all: &[T], most: usize, spot: fn(&T) -> &[u8]) -> Option<String> {
    all.last().filter(|_| all.len() == most).map(|last| hex(spot(last)))
}
fn more(next: &Value, empty: bool) -> String {
    match next.as_str() {
        Some(next) => format!("More: add --after {next}"),
        None if empty => "Nothing here. Run `ferry look` first".into(),
        None => "That's everything".into(),
    }
}
fn one_series(s: &Series, sending: &[i64]) -> Value {
    json!({
        "id": hex(&s.place), "title": s.title, "works": s.works, "cover": s.cover.map(|p| p.to_string()),
        "first": s.first.map(|p| p.to_string()), "sending": sending.contains(&s.id)
    })
}
pub(crate) fn series(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let all = shelf.series(&spot(a.text("after").unwrap_or(""))?, most)?;
    let sending = shelf.series_with(&share::sending(&shelf)?.1)?;
    let row = |s: &Series| one_series(s, &sending);
    let data = json!({ "series": all.iter().map(row).collect::<Vec<_>>(), "next": next(&all, most, |s| &s.spot) });
    let line = |s: &Series| format!("{} ({})\n", s.title, many(s.works, "work"));
    let text = all.iter().map(line).collect::<String>() + &more(&data["next"], all.is_empty());
    Ok(Answer::new(data, text))
}
pub(crate) fn works(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let after = spot(a.text("after").unwrap_or(""))?;
    let all = match a.text("series") {
        Some(id) => shelf.works_in(&unhex(id).ok_or("`series` isn't from the list of series")?, &after, most)?,
        None => shelf.works(&after, most)?,
    };
    let data = listed(&shelf, &all, most)?;
    let mut text = String::new();
    for w in &all {
        let series = w.series.as_deref().map(|s| format!("{s}, ")).unwrap_or_default();
        writeln!(text, "{series}{} ({}, {})", w.title, many(w.pages, "page"), size(w.bytes))?;
    }
    text += &more(&data["next"], all.is_empty());
    Ok(Answer::new(data, text))
}
/// One screen of the shelf. An app asks for the next one as you get near the end.
pub(crate) fn screen(shelf: &Shelf, after: &str, most: usize) -> R<Value> {
    listed(shelf, &shelf.works(&spot(after)?, most)?, most)
}
pub(crate) fn find(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let (hits, guess) = shelf.find(a.text("words").unwrap_or(""), most)?;
    let sending = shelf.series_with(&share::sending(&shelf)?.1)?;
    let mut text = String::new();
    if guess {
        text += if hits.is_empty() { "Nothing is called that" } else { "Nothing is called that. The closest:\n" };
    }
    let mut found = Vec::new();
    for h in &hits {
        let why = match h.kind {
            Kind::Series => String::new(),
            Kind::Work | Kind::Person | Kind::Tag => format!(": {}", h.name),
            Kind::Also => format!(", also called {}", h.name),
        };
        writeln!(text, "{}{why} ({})", h.series.title, many(h.series.works, "work"))?;
        let mut row = one_series(&h.series, &sending);
        row["matched"] = json!({ "kind": h.kind.name(), "name": h.name, "release": h.release.map(|p| p.to_string()) });
        found.push(row);
    }
    Ok(Answer::new(json!({ "series": found, "guess": guess && !hits.is_empty() }), text.trim_end().into()))
}
fn listed(shelf: &Shelf, all: &[Work], most: usize) -> R<Value> {
    let print = |p: Option<Print>| p.map(|p| p.to_string());
    let (_, sending) = share::sending(shelf)?;
    let row = |w: &Work| {
        json!({
            "title": w.title, "series": w.series, "pages": w.pages, "bytes": w.bytes,
            "release": print(w.release), "cover": print(w.cover),
            "sending": sending.contains(&w.id)
        })
    };
    let works: Vec<Value> = all.iter().map(row).collect();
    Ok(json!({ "works": works, "next": next(all, most, |w| &w.spot) }))
}
pub(crate) fn pages(a: &Asked) -> R<Answer> {
    let release = a.text("release").and_then(Print::read).ok_or("`release` isn't from the list of works")?;
    let data = chapter(&a.shelf()?, &release)?.ok_or("There's no such work on this shelf")?;
    let text = format!("{}, {}", data["title"], many(data["pages"].as_array().map_or(0, |p| p.len() as u64), "page"));
    Ok(Answer::new(data, text))
}
/// Everything a reader needs to lay out a whole work before any page arrives. `rows` says how many pages sit side by side
/// on a wide screen.
pub(crate) fn chapter(shelf: &Shelf, release: &Print) -> R<Option<Value>> {
    let Some(work) = shelf.work_of(release)? else { return Ok(None) };
    let found = shelf.pages_of(work.id)?;
    let row = |f: &Found| json!({ "print": f.print.to_string(), "wide": f.size.wide, "tall": f.size.tall });
    let pages: Vec<Value> = found.iter().map(row).collect();
    let rows = spread::rows(&found.iter().map(|f| f.size).collect::<Vec<_>>());
    Ok(Some(
        json!({ "title": work.title, "series": work.series, "pages": pages, "rows": rows, "leftward": work.leftward }),
    ))
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = s.as_bytes().as_chunks::<2>();
    let pair = |p: &[u8; 2]| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok();
    if rest.is_empty() { pairs.iter().map(pair).collect() } else { None }
}

pub(crate) fn pause(a: &Asked) -> R<Answer> {
    let off = a.yes("off");
    a.shelf()?.set("paused", if off { "0" } else { "1" })?;
    let text =
        if off { "Sharing again" } else { "Nothing is being sent to anybody. `ferry pause --off` starts it again" };
    Ok(Answer::new(json!({ "paused": !off }), text.into()))
}

pub(crate) fn news(a: &Asked) -> R<Answer> {
    let after = a.number("after").and_then(|n| i64::try_from(n).ok()).unwrap_or(0);
    let all = a.shelf()?.news(after, most(a))?;
    let line = |n: &crate::shelf::News| format!("{} {} {} {}\n", n.id, n.at, n.kind, n.about);
    let text = if all.is_empty() { "Nothing new".into() } else { all.iter().map(line).collect::<String>() };
    let next = all.last().map_or(after, |n| n.id);
    let row = |n: &crate::shelf::News| json!({ "id": n.id, "at": n.at, "kind": n.kind, "about": n.about });
    let data = json!({ "news": all.iter().map(row).collect::<Vec<_>>(), "next": next });
    Ok(Answer::new(data, text.trim_end().into()))
}

pub(crate) fn share(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let r = scan::scan(&shelf, Look::New, None)?;
    let key = disk::key(a.home)?;
    share::publish(&shelf, &key, a.text("name").unwrap_or("My shelf"))?;
    let open = a.yes("network");
    let port = u16::try_from(a.number("port").unwrap_or(7077)).map_err(|_| "a port is a number up to 65535")?;
    let door = TcpListener::bind((if open { "0.0.0.0" } else { "127.0.0.1" }, port))
        .map_err(|e| format!("I can't use port {port}: {e}. Try --port"))?;
    let port = door.local_addr()?.port();
    let me = if open { my_address() } else { "127.0.0.1".into() };
    let (page, link) = (format!("http://localhost:{port}/"), format!("http://{me}:{port}/#{}", key.public()));
    let (data, found) = found(&shelf, &r)?;
    let who = if open {
        "Anyone on your network can copy it"
    } else {
        "Only this computer can see it. Add --network to share it. From here"
    };
    let text = format!("{found}\n\nRead it here:\n  {page}\n\n{who}:\n  ferry copy '{link}' FOLDER");
    let (home, by) = (a.home.to_path_buf(), key.public());
    thread::spawn(move || share::run(shelf, home, by, door, None));
    let data = json!({ "page": page, "link": link, "network": open, "works": data["works"], "pages": data["pages"] });
    Ok(Answer { stay: true, ..Answer::new(data, text) })
}
/// Nothing is sent. This only asks which address the computer would use.
fn my_address() -> String {
    let ask = || {
        let s = UdpSocket::bind("0.0.0.0:0")?;
        s.connect("192.0.2.1:9")?;
        s.local_addr()
    };
    ask().map_or("YOUR-ADDRESS".into(), |x: std::net::SocketAddr| x.ip().to_string())
}

pub(crate) fn mend(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let done = repair::repair(&shelf, a.home, a.text("from"), keep_free(a), a.say)?;
    let shown = |p: &PathBuf| p.display().to_string();
    let mut text = match (done.files.len(), done.left.len()) {
        (0, 0) => "Nothing is damaged, as far as the last check knows".into(),
        (n, _) => {
            format!("Mended {}. {} came from somebody else", many(n as u64, "file"), many(done.fetched as u64, "page"))
        }
    };
    for (file, why) in &done.left {
        write!(text, "\n  ! {} wasn't touched. {why}", file.display())?;
    }
    for note in &done.lost {
        write!(text, "\n  ~ {note} was damaged too, and nobody can say what was in it, so it's left out")?;
    }
    let left = |(file, why): &(PathBuf, String)| json!({ "file": shown(file), "why": why });
    let data = json!({
        "mended": done.files.iter().map(shown).collect::<Vec<_>>(), "pages_fetched": done.fetched,
        "left": done.left.iter().map(left).collect::<Vec<_>>(), "notes_lost": done.lost
    });
    Ok(Answer { well: done.left.is_empty(), ..Answer::new(data, text) })
}
fn keep_free(a: &Asked) -> u64 {
    a.number("keep-free").unwrap_or(2).saturating_mul(1_000_000_000)
}
pub(crate) fn copy(a: &Asked) -> R<Answer> {
    let link = a.text("link").ok_or("Copy what? It needs a link")?;
    let d = copy::copy(link, a.folder, a.home, keep_free(a), a.say)?;
    let mut text = format!(
        "Copied {} from {}. {} fetched, {} already here",
        many(d.copied as u64, "work"),
        d.name,
        size(d.fetched),
        size(d.reused)
    );
    if d.had > 0 {
        write!(text, ", and {} you already had", many(d.had as u64, "work"))?;
    }
    let data = json!({
        "from": d.name, "copied": d.copied, "already_had": d.had, "bytes_fetched": d.fetched, "bytes_reused": d.reused
    });
    Ok(Answer::new(data, text))
}
