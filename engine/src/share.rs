//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, answers, coming, devices,
    disk::Bytes,
    door::Door,
    dress,
    guests::{Guests, write_down},
    limit::{self, Day},
    ours, reading, room, rounds,
    shelf::{Shelf, Stamp},
    sites, tls,
    turns::Turns,
    wire::{Timed, Wire},
};
use ferry_core::{
    Fault, Print, SecretKey,
    archive::Entry,
    http::{self, Refusal, Request, Thing},
};
use std::{
    fs::File,
    io::{self, Write},
    net::{IpAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

const JSON: &str = "application/json";
const GUESTS: usize = 256;
/// A browser uses about 6 at once and `ferry copy` uses 5.
const EACH: usize = 32;
const PATIENCE: Duration = Duration::from_secs(15);

fn one_work(shelf: &Shelf, print: &Print) -> R<Option<serde_json::Value>> {
    shelf.work_of(print)?.map(|w| reading::chapter(shelf, &w)).transpose()
}
/// A thread that crashed can't leave anything half done in these, so carry on with what's inside.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
struct Site {
    first: Mutex<Shelf>,
    spare: Mutex<Vec<Shelf>>,
    home: PathBuf,
    key: SecretKey,
    private: Arc<rustls::ServerConfig>,
    door: Mutex<Door>,
    guests: Mutex<Guests>,
    day: Mutex<Day>,
    turns: Turns,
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
    /// Whether there's enough of the day left to send them this. Your own computer is never counted.
    fn may_send(&self, who: IpAddr, n: u64) -> Option<u64> {
        if who.is_loopback() {
            return Some(0);
        }
        let most = self.with(limit::most).inspect_err(|e| eprintln!("ferry: {e}")).ok()?;
        lock(&self.day).take(answers::now(), who, n, most)
    }
    /// Writes down what was sent. They never got the last `left` bytes of it.
    fn sent(&self, day: u64, who: IpAddr, left: u64) {
        if who.is_loopback() {
            return;
        }
        let news = {
            let mut all = lock(&self.day);
            all.back(day, who, left);
            all.news(answers::now())
        };
        if let Some(news) = news {
            let _ = self.with(|s| s.set("sent", &news)).inspect_err(|e| eprintln!("ferry: {e}"));
        }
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
    fn send(self, from: u64, to: &mut impl Wire) -> io::Result<()> {
        match self {
            Body::Bytes(b) => to.write_all(b.get(from as usize..).unwrap_or(&[])),
            Body::Part(mut f, start, n) => to.pour(&mut f, start + from, n - from),
        }
    }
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
        // Only on a private line, and `talk` answers them there.
        Thing::Line | Thing::Pair(_) => Ok(None),
        Thing::Who => text(&site.key.public().to_string(), "text/plain"),
        Thing::Newest(key) if key == site.key.public() => {
            text(&site.with(|s| s.own("newest"))?.unwrap_or_default(), JSON)
        }
        // Other people's notices are theirs to give out. We only have their lists.
        Thing::Newest(_) => Ok(None),
        Thing::State => text(&site.with(answers::how)?.0.to_string(), JSON),
        Thing::Works => text(&site.with(|s| answers::screen(s, after, 60))?.to_string(), JSON),
        Thing::Work(print) => match site.with(|s| one_work(s, &print))? {
            Some(chapter) => text(&chapter.to_string(), JSON),
            None => Ok(None),
        },
        // Half a chapter is worth sharing too. Whoever asks can see which pages are here, and checks each one.
        // One that's leaving this device doesn't count as here.
        Thing::Have(print) => Ok(site
            .with(|s| {
                listed(s, &print)?
                    .filter(|_| matches!(room::leaving(s, &print), Ok(false)))
                    .map(|(_, prints)| coming::have(s, prints.into_iter()))
                    .transpose()
            })?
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
    let (Some(raw), Some(work)) = (shelf.release(print)?, shelf.work_of(print)?) else { return Ok(None) };
    Ok(Some((raw, shelf.pages_of(work.id)?.iter().map(|f| f.print).collect())))
}

/// Reads one request, up to 8 KB and 15 seconds. Nothing means they left.
fn listen(s: &mut impl Wire, kept: &mut Vec<u8>, pass: Option<&str>, owner: bool) -> Result<Option<Request>, Refusal> {
    let (mut b, mut seen) = ([0; 2048], 0);
    s.give(PATIENCE);
    let end = loop {
        if let Some(end) = http::end(kept, seen) {
            break end;
        }
        if kept.len() > http::HEAD {
            return Err(Refusal::TooMuch);
        }
        seen = kept.len();
        match s.read(&mut b) {
            Ok(0) | Err(_) => return Ok(None),
            Ok(n) => kept.extend(b.iter().take(n)),
        }
    };
    let head: Vec<u8> = kept.drain(..end).collect();
    http::request(&head, pass, owner).map(Some)
}
/// Reads what one of your devices is giving us. Some of it may have come with the question.
fn given(s: &mut impl Wire, kept: &mut Vec<u8>, size: u64) -> R<Vec<u8>> {
    if size > ours::MOST {
        return Err(Fault::TooBig.into());
    }
    let (size, mut b) = (size as usize, vec![0; 64 << 10]);
    let mut all: Vec<u8> = kept.drain(..size.min(kept.len())).collect();
    while all.len() < size {
        s.give(PATIENCE);
        let n = s.read(b.get_mut(..(size - all.len()).min(64 << 10)).unwrap_or_default())?;
        if n == 0 {
            return Err(Fault::Damaged.into());
        }
        all.extend(b.iter().take(n));
    }
    Ok(all)
}
fn serve(site: &Site, s: TcpStream) -> R<()> {
    let who = s.peer_addr()?.ip();
    let mut s = Timed::new(s, PATIENCE)?;
    if s.first()? == Some(tls::HELLO) {
        let (mut s, secret) = tls::answer(s, &site.private)?;
        return Ok(talk(site, who, Some(secret), &mut s)?);
    }
    Ok(talk(site, who, None, &mut s)?)
}
/// Answers one guest until they've had enough. `line` is what a private line has to be signed with.
fn talk(site: &Site, who: IpAddr, line: Option<Print>, s: &mut impl Wire) -> io::Result<()> {
    let (owner, mut kept, mut note) = (who.is_loopback(), vec![], None);
    loop {
        let asked = match listen(s, &mut kept, site.pass.as_deref(), owner) {
            Ok(Some(asked)) => asked,
            Ok(None) => return Ok(()),
            Err(no) => return s.write_all(no.reply().as_bytes()),
        };
        // Your own devices aren't guests, so they don't wait for a pause to end or count towards a limit.
        if line.is_some() {
            let given = |size| given(s, &mut kept, size);
            let ours = site.with(|shelf| devices::answer(shelf, &site.home, &asked, &mut note, given));
            if let (Some(thing), Some(said)) =
                (asked.thing, ours.inspect_err(|e| eprintln!("ferry: {e}")).ok().flatten())
            {
                let (head, from) = http::reply(&asked, thing, "application/octet-stream", said.len() as u64, &[]);
                s.write_all(head.as_bytes())?;
                if !asked.only_head {
                    Body::Bytes(said).send(from, s)?;
                }
                continue;
            }
        }
        if asked.gives.is_some() {
            return s.write_all(Refusal::NotHere.reply().as_bytes());
        }
        if !owner && site.with(|s| s.own("paused")).ok().flatten().is_some_and(|p| p == "1") {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
        let found = asked.may(owner).and_then(|thing| {
            let found = match (thing, line) {
                (Thing::Line, Some(line)) => tls::prove(line, &site.key).map(|raw| Some((Body::Bytes(raw), JSON))),
                _ => answer(site, thing, &asked.after),
            };
            Some((thing, found.inspect_err(|e| eprintln!("ferry: {e}")).ok()??))
        });
        if let Some((thing, (body, kind))) = found {
            // Only looked up when a website is asking, and every time, so changing your mind works at once.
            let sites = asked.site.as_ref().and_then(|_| site.with(sites::all).ok()).unwrap_or_default();
            let (head, from) = http::reply(&asked, thing, kind, body.size(), &sites);
            let n = head.len() as u64 + if asked.only_head { 0 } else { body.size() - from };
            let Some(day) = site.may_send(who, n) else { return s.write_all(Refusal::Busy.reply().as_bytes()) };
            let page = matches!(thing, Thing::File(_)) && kind != JSON && !owner && !asked.only_head;
            let turn = page.then(|| site.turns.wait(who));
            let before = s.sent();
            let done =
                s.write_all(head.as_bytes()).and_then(|()| if asked.only_head { Ok(()) } else { body.send(from, s) });
            site.sent(day, who, n.saturating_sub(s.sent() - before));
            drop(turn);
            done?;
            if let (Thing::File(page), true) = (thing, page) {
                // Bound to a name, so the lock is let go before the index is written.
                let news = lock(&site.guests).gave(who, page);
                if let Some(pages) = news {
                    let _ = site.with(|s| write_down(s, &pages)).inspect_err(|e| eprintln!("ferry: {e}"));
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
pub(crate) fn run(
    shelf: Shelf,
    home: PathBuf,
    key: SecretKey,
    private: Arc<rustls::ServerConfig>,
    listener: TcpListener,
    pass: Option<String>,
) {
    let door = Mutex::new(Door::new(GUESTS, EACH));
    let day = Mutex::new(Day::last(&shelf).unwrap_or_default());
    let site = Arc::new(Site {
        first: Mutex::new(shelf),
        spare: Mutex::default(),
        home,
        key,
        private,
        door,
        guests: Mutex::default(),
        day,
        turns: Turns::default(),
        pass,
    });
    rounds::start(&lock(&site.first), &site.home, site.pass.is_some(), &Arc::downgrade(&site));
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
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&site, s)));
            lock(&site.door).leave(who);
        });
    }
}
