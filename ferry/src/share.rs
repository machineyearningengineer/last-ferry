//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, answers,
    disk::Bytes,
    shelf::{Shelf, Stamp},
};
use ferry_core::{
    PublicKey, SecretKey,
    archive::Entry,
    door::Door,
    format::{Library, Release},
    http::{self, Refusal, Request, Thing},
    list,
    verdict::next_number,
};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime},
};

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
            let pages = shelf.pages_of(w.id)?.iter().map(|f| f.page()).collect();
            let release = Release { by, title: w.title, number: 1, docks: vec![], pages };
            // Only a folder of over 5,000 loose pictures is refused. It stays on your shelf, but isn't shared.
            shelf.sign(w.id, by, list::seal(&release, key).ok().as_deref())?;
        }
    }
    if shelf.own("changed")?.as_deref() != Some("0") || shelf.own("name")?.as_deref() != Some(name) {
        let last = shelf.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
        let number = next_number(last, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs());
        let raw = list::seal(&Library { by, name: name.into(), number, items: shelf.items()? }, key)?;
        shelf.set("library", std::str::from_utf8(&raw)?)?;
        shelf.set("number", &number.to_string())?;
        shelf.set("name", name)?;
        shelf.set("changed", "0")?;
    }
    shelf.commit()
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
        Thing::Home => text(include_str!("web/page.html"), "text/html; charset=utf-8"),
        Thing::Shelf => text(include_str!("web/shelf.js"), "text/javascript"),
        Thing::Client => text(include_str!("../../prototype/ferry.js"), "text/javascript"),
        Thing::Who => text(&site.by.to_string(), "text/plain"),
        Thing::Library => text(&site.with(|s| s.own("library"))?.unwrap_or_default(), "application/json"),
        Thing::State => text(&site.with(answers::how)?.0.to_string(), "application/json"),
        Thing::Works => text(&site.with(|s| answers::screen(s, after, 60))?.0.to_string(), "application/json"),
        Thing::Work(print) => match site.with(|s| answers::chapter(s, &print))? {
            Some(chapter) => text(&chapter.to_string(), "application/json"),
            None => Ok(None),
        },
        Thing::Release(print) => {
            Ok(site.with(|s| s.release(&print))?.map(|raw| (Body::Bytes(raw), "application/json")))
        }
        Thing::Page(print) => {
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
            Ok(None)
        }
    }
}

/// Reads one request, up to 8 KB and 15 seconds. Nothing means they left.
fn listen(s: &mut TcpStream, kept: &mut Vec<u8>) -> Result<Option<Request>, Refusal> {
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
    http::request(&head).map(Some)
}
fn serve(site: &Site, s: &mut TcpStream) -> io::Result<()> {
    let owner = s.peer_addr()?.ip().is_loopback();
    s.set_read_timeout(Some(PATIENCE))?;
    s.set_write_timeout(Some(PATIENCE * 2))?;
    s.set_nodelay(true)?;
    let mut kept = vec![];
    loop {
        let asked = match listen(s, &mut kept) {
            Ok(Some(asked)) => asked,
            Ok(None) => return Ok(()),
            Err(no) => return s.write_all(no.reply().as_bytes()),
        };
        let found = asked.thing.filter(|thing| owner || !thing.owners()).and_then(|thing| {
            let found = answer(site, thing, &asked.after).inspect_err(|e| eprintln!("ferry: {e}")).ok()??;
            Some((thing, found))
        });
        if let Some((thing, (body, kind))) = found {
            let (head, from) = http::reply(&asked, thing, kind, body.size());
            s.write_all(head.as_bytes())?;
            if !asked.only_head {
                body.send(from, s)?;
            }
        } else {
            s.write_all(Refusal::NotHere.reply().as_bytes())?;
        }
        if !asked.stay {
            return Ok(());
        }
    }
}

/// One thread for each guest. They mostly wait for the network, so a couple of hundred is fine, and past that we say
/// we're busy.
pub(crate) fn run(shelf: Shelf, home: PathBuf, by: PublicKey, listener: TcpListener) {
    let door = Mutex::new(Door::new(GUESTS, EACH));
    let site = Arc::new(Site { first: Mutex::new(shelf), spare: Mutex::default(), home, by, door });
    for s in listener.incoming() {
        let Ok(mut s) = s else {
            thread::sleep(Duration::from_millis(20));
            continue;
        };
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
