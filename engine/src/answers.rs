//! What each action finds. Every answer comes in two forms from the same facts.
use crate::{
    R,
    about::Kind,
    actions::{Answer, Asked},
    copy::KEEP,
    devices, disk, gone, guests, handover, invite, owner,
    reading::{chapters, one_work},
    repair,
    scan::{self, Look, Report},
    share,
    shelf::{Series, Shelf, Total, Work},
    sign, size, tls,
};
use serde_json::{Value, json};
use std::{
    fmt::Write,
    io::ErrorKind,
    net::{TcpListener, UdpSocket},
    path::PathBuf,
    thread,
    time::SystemTime,
};

pub(crate) fn many(n: u64, one: &str) -> String {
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
    let ((people, _), paused) = (guests::sending(shelf)?, shelf.own("paused")?.is_some_and(|p| p == "1"));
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
    gone::settle(&shelf)?;
    let r = scan::scan(&shelf, if a.yes("again") { Look::Again } else { Look::New }, hands(a))?;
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
    Ok(Answer::new(data, text))
}

pub(crate) fn check(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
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

pub(crate) fn most(a: &Asked) -> usize {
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
pub(crate) fn more(next: &Value, empty: bool) -> String {
    match next.as_str() {
        Some(next) => format!("More: add --after {next}"),
        None if empty => "Nothing here. Run `ferry look` first".into(),
        None => "That's everything".into(),
    }
}
/// The series somebody is being sent something from.
pub(crate) fn sending(shelf: &Shelf) -> R<Vec<i64>> {
    shelf.series_with(&guests::sending(shelf)?.1)
}
pub(crate) fn one_series(s: &Series, sending: &[i64]) -> Value {
    json!({
        "id": hex(&s.place), "title": s.title, "works": s.works, "here": s.saved, "chapters": s.chapters, "cover": s.cover.map(|p| p.to_string()),
        "first": s.first.map(|p| p.to_string()), "read": s.done, "sending": sending.contains(&s.id)
    })
}
pub(crate) fn series(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let all = shelf.series(&spot(a.text("after").unwrap_or(""))?, most)?;
    let sending = sending(&shelf)?;
    let row = |s: &Series| one_series(s, &sending);
    let data = json!({ "series": all.iter().map(row).collect::<Vec<_>>(), "next": next(&all, most, |s| &s.spot) });
    let line = |s: &Series| format!("{} ({})\n", s.title, many(s.chapters, "chapter"));
    let text = all.iter().map(line).collect::<String>() + &more(&data["next"], all.is_empty());
    Ok(Answer::new(data, text))
}
pub(crate) fn works(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let after = spot(a.text("after").unwrap_or(""))?;
    if let Some(id) = a.text("series") {
        let series = unhex(id).ok_or("`series` isn't from the list of series")?;
        // These are the best ones, not the next ones, so there's nowhere to carry on from.
        let (all, next) = match a.text("words") {
            Some(words) => (shelf.works_called(&series, words, most)?, None),
            None => {
                let all = shelf.chapters_in(&series, &after, most)?;
                let next = next(&all, most, |c| &c.spot);
                (all, next)
            }
        };
        return chapters(&all, next, &guests::sending(&shelf)?.1);
    }
    if a.text("words").is_some() {
        return Err("`words` looks in one `series`. `find` looks everywhere".into());
    }
    let all = shelf.works(&after, most)?;
    let data = listed(&shelf, &all, most)?;
    let mut text = String::new();
    for w in &all {
        let series = w.series.as_deref().map(|s| format!("{s}, ")).unwrap_or_default();
        let name = if series.is_empty() { &w.title } else { &w.label };
        writeln!(text, "{series}{name} ({}, {})", many(w.pages, "page"), size(w.bytes))?;
    }
    text += &more(&data["next"], all.is_empty());
    Ok(Answer::new(data, text))
}
/// One screen of the shelf. An app asks for the next one as you get near the end.
pub(crate) fn screen(shelf: &Shelf, after: &str, most: usize) -> R<Value> {
    listed(shelf, &shelf.shared(&spot(after)?, most)?, most)
}
pub(crate) fn find(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let (hits, guess) = shelf.find(a.text("words").unwrap_or(""), most)?;
    let sending = sending(&shelf)?;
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
        writeln!(text, "{}{why} ({})", h.series.title, many(h.series.chapters, "chapter"))?;
        let mut row = one_series(&h.series, &sending);
        row["matched"] = json!({ "kind": h.kind.name(), "name": h.name, "release": h.release.map(|p| p.to_string()) });
        found.push(row);
    }
    Ok(Answer::new(json!({ "series": found, "guess": guess && !hits.is_empty() }), text.trim_end().into()))
}
fn listed(shelf: &Shelf, all: &[Work], most: usize) -> R<Value> {
    let (_, sending) = guests::sending(shelf)?;
    let works: Vec<Value> = all.iter().map(|w| one_work(w, &sending)).collect();
    Ok(json!({ "works": works, "next": next(all, most, |w| &w.spot) }))
}
pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub(crate) fn unhex(s: &str) -> Option<Vec<u8>> {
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
    match a.text("name") {
        Some(name) => sign::publish(&shelf, &key, name)?,
        None => sign::refresh(&shelf, a.home)?,
    }
    let open = a.yes("network");
    let port =
        u16::try_from(a.number("port").unwrap_or(owner::PORT.into())).map_err(|_| "a port is a number up to 65535")?;
    let bind = || {
        TcpListener::bind((if open { "0.0.0.0" } else { "127.0.0.1" }, port)).map_err(|e| {
            let already = owner::already(&shelf, a.home, port).filter(|_| e.kind() == ErrorKind::AddrInUse);
            format!("I can't use port {port}: {e}. Try --port{}", already.unwrap_or_default())
        })
    };
    let door = handover::door().map_or_else(bind, Ok)?;
    let port = door.local_addr()?.port();
    let me = if open { my_address() } else { "127.0.0.1".into() };
    shelf.set("port", &port.to_string())?;
    let (page, link) = (owner::link(&shelf, a.home)?, format!("http://{me}:{port}/#{}", key.public()));
    let (data, found) = found(&shelf, &r)?;
    let link = (open && invite::is_public(&shelf)?).then_some(link);
    let who = match &link {
        Some(link) => {
            format!("It's public, so anybody who can reach this computer can copy it:\n  ferry copy '{link}' FOLDER")
        }
        None if open => {
            "Only your own devices and people you invite can come in. To invite somebody:\n  ferry invite NAME FOLDER"
                .into()
        }
        None => "Only this computer can see it. Add --network to share it".into(),
    };
    let text = format!(
        "{found}\n\nRead it here, on this computer. The link shows it's you, so keep it to yourself:\n  {page}\n\n{who}"
    );
    let (home, private) = (a.home.to_path_buf(), tls::server()?);
    let pass = owner::Pass { secret: owner::page(a.home)?, app: false };
    let (mine, name, at) = (shelf.again(a.home)?, key.public(), a.home.to_path_buf());
    let here = move || open.then(|| format!("http://{}:{port}/#{name}", my_address()));
    mine.set("door", &here().unwrap_or_default())?;
    thread::spawn(move || devices::keep_up(&mine, &at, here));
    thread::spawn(move || share::run(shelf, home, key, private, door, pass));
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
    let done = repair::repair(&shelf, a.home, a.text("from"), keep_free(a), repair::Care::Tell, a.say)?;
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
pub(crate) fn keep_free(a: &Asked) -> u64 {
    a.number("keep-free").map_or(KEEP, |gb| gb.saturating_mul(1_000_000_000))
}
