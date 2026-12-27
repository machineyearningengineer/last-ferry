//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, answers, devices,
    door::{Door, Seat},
    given::{Body, answer},
    guests::{Guests, write_down},
    handover::{self, Busy, Desk},
    invite,
    limit::{self, Day},
    ours,
    owner::{self, Pass},
    reading, rounds,
    shelf::Shelf,
    sites, tls,
    turns::Turns,
    wire::{Timed, Wire},
};
use ferry_core::{
    Fault, Print, SecretKey,
    http::{self, Caller, Refusal, Thing},
};
use std::{
    io::{self, Write},
    net::{IpAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

pub(crate) const JSON: &str = "application/json";
const GUESTS: usize = 256;
/// A browser uses about 6 at once and `ferry copy` uses 5.
const EACH: usize = 32;
/// The same, for somebody who hasn't shown who they are. It would take a dozen of them to fill the places for anybody.
const FEW: usize = 16;
/// Kept for people we know. Everybody else shares what's left, so strangers can't shut your own devices out.
const KNOWN: usize = 64;
/// The most that saying where you are may take.
const SMALL: u64 = 1 << 10;
const PATIENCE: Duration = Duration::from_secs(15);
/// From coming in to the end of the first question. A stranger can't hold a place longer than this.
const FIRST: Duration = Duration::from_secs(10);

/// One guest's place at the door. It's given back however they leave.
struct Guest<'a> {
    site: &'a Site,
    who: IpAddr,
    seat: Seat,
    shown: bool,
}
impl Guest<'_> {
    /// They've shown they're one of us.
    fn known(&mut self) {
        if !self.shown {
            lock(&self.site.door).known(self.who, self.seat);
            (self.seat, self.shown) = (Seat::Known, true);
        }
    }
}
impl Drop for Guest<'_> {
    fn drop(&mut self) {
        let mut door = lock(&self.site.door);
        door.leave(self.who, self.seat);
        // They never showed it, so the next one from there is anybody again. Their invitation may have ended.
        if !self.shown {
            door.forget(self.who);
        }
    }
}

/// A thread that crashed can't leave anything half done in these, so carry on with what's inside.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
pub(crate) struct Site {
    first: Mutex<Shelf>,
    spare: Mutex<Vec<Shelf>>,
    pub(crate) home: PathBuf,
    pub(crate) key: SecretKey,
    private: Arc<rustls::ServerConfig>,
    door: Mutex<Door>,
    guests: Mutex<Guests>,
    day: Mutex<Option<Day>>,
    turns: Turns,
    desk: Desk,
    pub(crate) pass: Pass,
}
impl Site {
    /// Each guest borrows a way into the index and gives it back, so nobody waits for anybody else.
    pub(crate) fn with<T>(&self, f: impl FnOnce(&Shelf) -> R<T>) -> R<T> {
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
    /// Whether there's enough of the day left to send them this. With no `who` it isn't counted.
    fn may_send(&self, who: Option<IpAddr>, n: u64) -> Option<u64> {
        let Some(who) = who else { return Some(0) };
        self.with(|shelf| {
            let most = limit::most(shelf)?;
            let mut day = lock(&self.day);
            if day.is_none() {
                *day = Some(Day::last(shelf)?);
            }
            Ok(day.as_mut().and_then(|d| d.take(answers::now(), who, n, most)))
        })
        .inspect_err(|e| eprintln!("ferry: {e}"))
        .ok()
        .flatten()
    }
    /// Writes down what was sent. They never got the last `left` bytes of it.
    fn sent(&self, day: u64, who: Option<IpAddr>, requested: u64, left: u64) {
        let Some(who) = who else { return };
        if let Some(all) = lock(&self.day).as_mut()
            && let Err(e) = all.finish(&lock(&self.first), day, who, requested, left)
        {
            eprintln!("ferry: {e}");
        }
    }
}

/// Reads the top of one request, up to 8 KB. Nothing means they left.
fn listen(s: &mut impl Wire, kept: &mut Vec<u8>) -> Result<Option<Vec<u8>>, Refusal> {
    let (mut b, mut seen) = ([0; 2048], 0);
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
    Ok(Some(kept.drain(..end).collect()))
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
fn serve(site: &Site, s: TcpStream, who: Guest<'_>, guest: Busy<'_>) -> R<()> {
    let mut s = Timed::new(s, PATIENCE)?;
    s.give(FIRST);
    if s.first()? == Some(tls::HELLO) {
        let (mut s, secret) = tls::answer(s, &site.private)?;
        return Ok(talk(site, who, Some(secret), &mut s, guest)?);
    }
    Ok(talk(site, who, None, &mut s, guest)?)
}
/// Answers one guest until they've had enough. `line` is what only the two ends of a private line know.
///
/// Until we know who it is, every answer is the same few bytes, whatever they asked and however they asked it. So a
/// stranger can't learn whose ferry this is, what's on it, or what state it's in.
fn talk(site: &Site, mut at: Guest<'_>, line: Option<Print>, s: &mut impl Wire, guest: Busy<'_>) -> io::Result<()> {
    let (who, mut kept, mut note, mut guest, mut way) = (at.who, vec![], None, Some(guest), None);
    let near = who.is_loopback();
    loop {
        // The first question is timed from when they came in. Each one after that gets time of its own.
        if guest.is_none() {
            s.give(PATIENCE);
        }
        let (heard, caller) = match listen(s, &mut kept) {
            Ok(Some(head)) => owner::who(site, &head, near, line, &mut way),
            Ok(None) => return Ok(()),
            Err(no) => (Err(no), invite::asking(site, line, None, &mut way)),
        };
        s.give(PATIENCE);
        let asked = match http::admit(heard, caller) {
            Ok(asked) => asked,
            Err(no) => return s.write_all(no.reply().as_bytes()),
        };
        if !(site.pass.app && caller == Caller::Owner) && crate::disk::sharing(&site.home).is_err() {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
        if matches!(way.as_ref().map(|way| way.caller), Some(Caller::Mine | Caller::Guest)) {
            at.known();
        }
        // Between two questions they aren't being served, so nobody waits for them.
        let _busy = guest.take().unwrap_or_else(|| site.desk.start());
        // Your own devices aren't guests, so they don't wait for a pause to end or count towards a limit.
        if line.is_some() {
            let given = |size| given(s, &mut kept, size);
            let ours = site.with(|shelf| devices::answer(shelf, &site.home, &asked, caller, &mut note, given));
            if let (Some(thing), Some(said)) =
                (asked.thing, ours.inspect_err(|e| eprintln!("ferry: {e}")).ok().flatten())
            {
                let (head, from) = http::reply(&asked, thing, "application/octet-stream", said.len() as u64, &[]);
                s.write_all(head.as_bytes())?;
                if !asked.only_head {
                    Body::Bytes(said).send(from, s, &mut |_| ())?;
                }
                if site.desk.leaving() {
                    return Ok(());
                }
                continue;
            }
        }
        // Where you are, from our own page on your own computer. A website open there isn't the owner.
        if let (Some(size @ ..=SMALL), Some(Thing::Places)) = (asked.gives, asked.may(caller)) {
            let taken = given(s, &mut kept, size).and_then(|raw| site.with(|shelf| reading::placed(shelf, &raw)));
            let ok = taken.inspect_err(|e| eprintln!("ferry: {e}")).is_ok();
            let (head, _) = http::reply(&asked, Thing::Places, JSON, 0, &[]);
            s.write_all(if ok { head } else { Refusal::NotHere.reply() }.as_bytes())?;
            if !ok || !asked.stay || site.desk.leaving() {
                return Ok(());
            }
            continue;
        }
        if asked.gives.is_some() {
            return s.write_all(Refusal::NotHere.reply().as_bytes());
        }
        // A temporary failure to read the owner's setting must not resume guest delivery.
        if caller == Caller::Guest && site.with(Shelf::guest_pause).unwrap_or(true) {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
        let found = asked.may(caller).and_then(|thing| {
            let found = match (thing, line) {
                (Thing::Line(_), Some(line)) => tls::prove(line, &site.key).map(|raw| Some((Body::Bytes(raw), JSON))),
                _ if let Some(scope) = way.as_ref().and_then(|w| w.scope) => {
                    crate::given::limited(site, thing, scope, asked.only_head)
                }
                _ => answer(site, thing, &asked.after, asked.sees_all(caller), asked.only_head),
            };
            Some((thing, found.inspect_err(|e| eprintln!("ferry: {e}")).ok()??))
        });
        if let Some((thing, (body, kind))) = found {
            // Only looked up when a website is asking, and every time, so changing your mind works at once.
            let sites = asked.site.as_ref().and_then(|_| site.with(sites::all).ok()).unwrap_or_default();
            let (head, from) = http::reply(&asked, thing, kind, body.size(), &sites);
            let n = head.len() as u64 + if asked.only_head { 0 } else { body.size() - from };
            let counted = (caller == Caller::Guest).then_some(who);
            let Some(day) = site.may_send(counted, n) else { return s.write_all(Refusal::Busy.reply().as_bytes()) };
            let page = matches!(thing, Thing::File(_)) && kind != JSON && caller != Caller::Owner && !asked.only_head;
            let mut turn = page.then(|| site.turns.wait(who, body.size() - from));
            let mut gone = |n| turn.iter_mut().for_each(|turn| turn.sent(n));
            let before = s.sent();
            let done = s
                .write_all(head.as_bytes())
                .and_then(|()| if asked.only_head { Ok(()) } else { body.send(from, s, &mut gone) });
            site.sent(day, counted, n, n.saturating_sub(s.sent() - before));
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
        // Whoever's next is answered by the new one, on a new line.
        if !asked.stay || site.desk.leaving() {
            return Ok(());
        }
    }
}

/// Lets guests in for ever. An app's door is only for whoever knows its `pass`.
///
/// One thread for each guest. They mostly wait for the network, so a couple of hundred is fine, and past that we say
/// we're busy.
pub(crate) fn run(
    shelf: Shelf,
    home: PathBuf,
    key: SecretKey,
    private: Arc<rustls::ServerConfig>,
    listener: TcpListener,
    pass: Pass,
) {
    let door = Mutex::new(Door::new(GUESTS, EACH, FEW, KNOWN));
    let site = Arc::new(Site {
        first: Mutex::new(shelf),
        spare: Mutex::default(),
        home,
        key,
        private,
        door,
        guests: Mutex::default(),
        day: Mutex::new(None),
        turns: Turns::default(),
        desk: Desk::default(),
        pass,
    });
    rounds::start(&lock(&site.first), &site.home, site.pass.app, &Arc::downgrade(&site));
    // An app is updated by its store.
    if !site.pass.app {
        match (listener.try_clone(), lock(&site.first).root.clone()) {
            (Ok(door), folder) => {
                let site = site.clone();
                thread::spawn(move || handover::watch(&site.desk, &door, &folder, &site.home));
            }
            (Err(e), _) => eprintln!("ferry: {e}"),
        }
    }
    let mut failed = 0;
    let next = || {
        site.desk.hold();
        listener.incoming().next()
    };
    for s in std::iter::from_fn(next) {
        let Ok(mut s) = s else {
            // A phone takes the door away while an app sleeps, and it never comes back. Anything else gets better.
            failed += 1;
            if site.pass.app && failed > 50 {
                return;
            }
            thread::sleep(Duration::from_millis(20));
            continue;
        };
        failed = 0;
        let Ok(who) = s.peer_addr().map(|a| a.ip()) else { continue };
        let Some(seat) = lock(&site.door).enter(who) else {
            let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
            let _ = s.write_all(Refusal::Busy.reply().as_bytes());
            continue;
        };
        // Counted from here, so nobody who's just come in is forgotten.
        site.desk.enter();
        let site = site.clone();
        thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                serve(&site, s, Guest { site: &site, who, seat, shown: false }, site.desk.guest())
            }));
        });
    }
}
