//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, answers, coming,
    disk::Bytes,
    dress, reading,
    shelf::{Shelf, Stamp},
};
use ferry_core::{
    Print, PublicKey, SecretKey,
    archive::Entry,
    door::Door,
    format::{Latest, Library, Release},
    http::{self, Refusal, Request, Thing},
    list,
    verdict::next_number,
};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    net::{IpAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime},
};

const JSON: &str = "application/json";
const GUESTS: usize = 256;
/// A browser uses about 6 at once and `ferry copy` uses 5.
const EACH: usize = 32;
const PATIENCE: Duration = Duration::from_secs(15);

/// Signs what's new, and one shelf that points at everything. A publisher's own seal is passed on untouched. If nothing
/// changed since last time, this does nothing.
pub(crate) fn publish(shelf: &Shelf, key: &SecretKey, name: &str) -> R<()> {
    let by = key.public();
    shelf.begin()?;
    loop {
        let some = shelf.unsigned(100)?;
        if some.is_empty() {
            break;
        }
        for w in some {
            let found = shelf.pages_of(w.id)?;
            let pages = found.iter().map(|f| f.page()).collect();
            let release = Release { by, title: w.title, number: 1, docks: vec![], pages };
            // Only a folder of over 5,000 loose pictures is refused. It stays on your shelf, but isn't shared.
            shelf.sign(w.id, &found, by, list::seal(&release, key).ok().as_deref())?;
        }
    }
    let own =
        |field, value| Ok::<_, Box<dyn std::error::Error + Send + Sync>>(shelf.own(field)?.as_deref() == Some(value));
    if !own("changed", "0")? || !own("name", name)? || shelf.own("newest")?.is_none() {
        let last = shelf.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
        let number = next_number(last, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs());
        let raw = list::seal(&Library { by, name: name.into(), number, items: shelf.items()? }, key)?;
        let now = Latest { by, number, list: Print::of(&raw) };
        shelf.set("library", std::str::from_utf8(&raw)?)?;
        shelf.set("newest", std::str::from_utf8(&list::seal(&now, key)?)?)?;
        shelf.set("list", &now.list.to_string())?;
        shelf.set("number", &number.to_string())?;
        shelf.set("name", name)?;
        shelf.set("changed", "0")?;
    }
    shelf.commit()
}

/// How long after the last page we still say we're sending to somebody.
const LINGER: Duration = Duration::from_secs(5);
/// Who had a page from us lately, and which one.
#[derive(Default)]
struct Guests {
    last: HashMap<IpAddr, (Instant, Print)>,
    told: Option<Instant>,
}
impl Guests {
    /// Remembers it. About once a second it also says who to write down, so the index isn't written for every page.
    fn gave(&mut self, who: IpAddr, page: Print) -> Option<Vec<Print>> {
        let now = Instant::now();
        self.last.insert(who, (now, page));
        if self.told.is_some_and(|at| now - at < Duration::from_secs(1)) {
            return None;
        }
        self.told = Some(now);
        self.last.retain(|_, (at, _)| now - *at < LINGER);
        Some(self.last.values().map(|(_, page)| *page).collect())
    }
}
/// Who we're sending to, and which works. Any program with this shelf open can ask, and it goes stale by itself.
pub(crate) fn sending(shelf: &Shelf) -> R<(usize, Vec<i64>)> {
    let Some(said) = shelf.own("sending")? else { return Ok((0, vec![])) };
    let (at, people, works): (u64, usize, Vec<i64>) = serde_json::from_str(&said)?;
    Ok(if answers::now().saturating_sub(at) > LINGER.as_secs() { (0, vec![]) } else { (people, works) })
}
fn one_work(shelf: &Shelf, print: &Print) -> R<Option<serde_json::Value>> {
    shelf.work_of(print)?.map(|w| reading::chapter(shelf, &w)).transpose()
}
fn write_down(shelf: &Shelf, pages: &[Print]) -> R<()> {
    let mut works = vec![];
    for page in pages {
        works.extend(shelf.work_with(page)?);
    }
    works.sort_unstable();
    works.dedup();
    shelf.set("sending", &serde_json::to_string(&(answers::now(), pages.len(), works))?)
}

/// A thread that crashed can't leave anything half done in these, so carry on with what's inside.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
struct Site {
    first: Mutex<Shelf>,
    spare: Mutex<Vec<Shelf>>,
    home: PathBuf,
    by: PublicKey,
    door: Mutex<Door>,
    guests: Mutex<Guests>,
    pass: Option<String>,
}
impl Site {
    /// Each guest borrows a way into the index and gives it back, so nobody waits for anybody else.
    fn with<T>(&self, f: impl FnOnce(&Shelf) -> R<T>) -> R<T> {
        let spare = lock(&self.spare).pop();
        let mine = match spare {
            Some(s) => s,
            None => lock(&self.first).again(&self.home)?,
        };
        let out = f(&mine);
        let mut all = lock(&self.spare);
        if all.len() < 16 {
            all.push(mine);
        }
        out
    }
}

enum Body {
    Bytes(Vec<u8>),
    Part(File, u64, u64),
}
impl Body {
    fn size(&self) -> u64 {
        match self {
            Body::Bytes(b) => b.len() as u64,
            Body::Part(_, _, n) => *n,
        }
    }
    fn send(self, from: u64, to: &mut TcpStream) -> io::Result<()> {
        match self {
            Body::Bytes(b) => to.write_all(b.get(from as usize..).unwrap_or(&[])),
            Body::Part(mut f, start, n) => pour(&mut f, start + from, n - from, to),
        }
    }
}
/// On Linux this never brings the page into our program: the disk hands it to the network. Elsewhere it goes through in
/// large pieces.
fn pour(f: &mut File, start: u64, n: u64, to: &mut TcpStream) -> io::Result<()> {
    f.seek(SeekFrom::Start(start))?;
    let mut f = f.take(n);
    let sent = if cfg!(target_os = "linux") {
        io::copy(&mut f, to)?
    } else {
        let (mut b, mut sent) = (vec![0; (256 << 10).min(n as usize + 1)], 0);
        loop {
            let k = f.read(&mut b)?;
            if k == 0 {
                break sent;
            }
            to.write_all(b.get(..k).unwrap_or(&[]))?;
            sent += k as u64;
        }
    };
    if sent == n { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}

fn answer(site: &Site, thing: Thing, after: &str) -> R<Option<(Body, &'static str)>> {
    let text = |s: &str, kind| Ok(Some((Body::Bytes(s.as_bytes().to_vec()), kind)));
    match thing {
        Thing::Home => text(&dress::page(&site.home), "text/html; charset=utf-8"),
        Thing::Script(path) => {
            let script = match path {
                "/shelf.js" => include_str!("web/shelf.js"),
                "/ferry.js" => include_str!("../../prototype/ferry.js"),
                "/keys.js" => include_str!("../../prototype/keys.js"),
                "/mldsa.js" => include_str!("../../prototype/mldsa.js"),
                _ => return Ok(None),
            };
            text(script, "text/javascript")
        }
        Thing::Who => text(&site.by.to_string(), "text/plain"),
        Thing::Newest(key) if key == site.by => text(&site.with(|s| s.own("newest"))?.unwrap_or_default(), JSON),
        // Other people's notices are theirs to give out. We only have their lists.
        Thing::Newest(_) => Ok(None),
        Thing::State => text(&site.with(answers::how)?.0.to_string(), JSON),
        Thing::Works => text(&site.with(|s| answers::screen(s, after, 60))?.to_string(), JSON),
        Thing::Work(print) => match site.with(|s| one_work(s, &print))? {
            Some(chapter) => text(&chapter.to_string(), JSON),
            None => Ok(None),
        },
        // Half a chapter is worth sharing too. Whoever asks can see which pages are here, and checks each one.
        Thing::Have(print) => Ok(site
            .with(|s| listed(s, &print)?.map(|(_, prints)| coming::have(s, prints.into_iter())).transpose())?
            .map(|have| (Body::Bytes(have.bits().to_vec()), "application/octet-stream"))),
        Thing::File(print) => {
            for p in site.with(|s| s.places(&print))? {
                // If the file changed since we read it, those bytes may be something else now. Try the next place.
                let Ok(f) = File::open(&p.path) else { continue };
                let now = Stamp::of(&f.metadata()?);
                if now.size != p.stamp.size || (p.stamp.changed != -1 && now != p.stamp) {
                    continue;
                }
                let x = p.found;
                if !x.squeezed {
                    return Ok(Some((Body::Part(f, x.start, x.packed), x.picture.mime())));
                }
                let entry =
                    Entry { name: x.name, start: x.start, packed: x.packed, size: x.bytes, squeezed: true, crc: 0 };
                if let Ok(b) = entry.bytes(&Bytes(&f, now.size as u64)) {
                    return Ok(Some((Body::Bytes(b), x.picture.mime())));
                }
            }
            if let Some((f, size, picture)) = coming::page(&site.with(|s| Ok(s.root.clone()))?, &print) {
                return Ok(Some((Body::Part(f, 0, size), picture.mime())));
            }
            if site.with(|s| s.own("list"))?.is_some_and(|list| list == print.to_string()) {
                return text(&site.with(|s| s.own("library"))?.unwrap_or_default(), JSON);
            }
            Ok(site.with(|s| listed(s, &print))?.map(|(raw, _)| (Body::Bytes(raw), JSON)))
        }
    }
}
/// A signed list and the pages on it, whether the chapter is finished or still arriving.
fn listed(shelf: &Shelf, print: &Print) -> R<Option<(Vec<u8>, Vec<Print>)>> {
    if let Some(raw) = shelf.release(print)? {
        let Some(work) = shelf.work_of(print)? else { return Ok(None) };
        return Ok(Some((raw, shelf.pages_of(work.id)?.iter().map(|f| f.print).collect())));
    }
    let Some(note) = coming::find(&shelf.root, print) else { return Ok(None) };
    let (raw, list) = note.list(&shelf.root)?;
    Ok(Some((raw, list.pages.iter().map(|p| p.print).collect())))
}

/// Reads one request, up to 8 KB and 15 seconds. Nothing means they left.
fn listen(s: &mut TcpStream, kept: &mut Vec<u8>, pass: Option<&str>) -> Result<Option<Request>, Refusal> {
    let (began, mut b, mut seen) = (Instant::now(), [0; 2048], 0);
    let end = loop {
        if let Some(end) = http::end(kept, seen) {
            break end;
        }
        if kept.len() > http::HEAD {
            return Err(Refusal::TooMuch);
        }
        if began.elapsed() > PATIENCE {
            return Ok(None);
        }
        seen = kept.len();
        match s.read(&mut b) {
            Ok(0) | Err(_) => return Ok(None),
            Ok(n) => kept.extend(b.iter().take(n)),
        }
    };
    let head: Vec<u8> = kept.drain(..end).collect();
    http::request(&head, pass).map(Some)
}
fn serve(site: &Site, s: &mut TcpStream) -> io::Result<()> {
    let who = s.peer_addr()?.ip();
    let owner = who.is_loopback();
    s.set_read_timeout(Some(PATIENCE))?;
    s.set_write_timeout(Some(PATIENCE * 2))?;
    s.set_nodelay(true)?;
    let mut kept = vec![];
    loop {
        let asked = match listen(s, &mut kept, site.pass.as_deref()) {
            Ok(Some(asked)) => asked,
            Ok(None) => return Ok(()),
            Err(no) => return s.write_all(no.reply().as_bytes()),
        };
        if !owner && site.with(|s| s.own("paused")).ok().flatten().is_some_and(|p| p == "1") {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
        let found = asked.thing.filter(|thing| owner || !thing.owners()).and_then(|thing| {
            let found = answer(site, thing, &asked.after).inspect_err(|e| eprintln!("ferry: {e}")).ok()??;
            Some((thing, found))
        });
        if let Some((thing, (body, kind))) = found {
            let (head, from) = http::reply(&asked, thing, kind, body.size());
            s.write_all(head.as_bytes())?;
            if !asked.only_head {
                body.send(from, s)?;
                if let (Thing::File(page), false, true) = (thing, owner, kind != JSON) {
                    // Bound to a name, so the lock is let go before the index is written.
                    let news = lock(&site.guests).gave(who, page);
                    if let Some(pages) = news {
                        let _ = site.with(|s| write_down(s, &pages)).inspect_err(|e| eprintln!("ferry: {e}"));
                    }
                }
            }
        } else {
            s.write_all(Refusal::NotHere.reply().as_bytes())?;
        }
        if !asked.stay {
            return Ok(());
        }
    }
}

/// Lets guests in for ever. With a `pass`, only for whoever knows it.
///
/// One thread for each guest. They mostly wait for the network, so a couple of hundred is fine, and past that we say
/// we're busy.
pub(crate) fn run(shelf: Shelf, home: PathBuf, by: PublicKey, listener: TcpListener, pass: Option<String>) {
    let door = Mutex::new(Door::new(GUESTS, EACH));
    let site = Arc::new(Site {
        first: Mutex::new(shelf),
        spare: Mutex::default(),
        home,
        by,
        door,
        guests: Mutex::default(),
        pass,
    });
    let mut failed = 0;
    for s in listener.incoming() {
        let Ok(mut s) = s else {
            // A phone takes the door away while an app sleeps, and it never comes back. Anything else gets better.
            failed += 1;
            if site.pass.is_some() && failed > 50 {
                return;
            }
            thread::sleep(Duration::from_millis(20));
            continue;
        };
        failed = 0;
        let Ok(who) = s.peer_addr().map(|a| a.ip()) else { continue };
        if !lock(&site.door).enter(who) {
            let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
            let _ = s.write_all(Refusal::Busy.reply().as_bytes());
            continue;
        }
        let site = site.clone();
        thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&site, &mut s)));
            drop(s);
            lock(&site.door).leave(who);
        });
    }
}
