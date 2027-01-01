//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, apps, community, devices,
    door::{Door, Seat},
    given::{Body, Reader, answer},
    guests::{Guests, write_down},
    handover::{self, Busy, Desk},
    hear::{given, listen},
    invite,
    limit::Day,
    outside,
    owner::{self, From, Pass},
    reading, rounds,
    shelf::Shelf,
    sites, tls,
    turns::Turns,
    typed,
    wire::{Timed, Wire},
};
use ferry_core::{
    Print, SecretKey,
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

mod sent;
pub(crate) const JSON: &str = "application/json";
const GUESTS: usize = 256;
const EACH: usize = 32; // Per known guest. A browser uses about six connections and a copy uses five.
const FEW: usize = 16; // Per unidentified guest.
const KNOWN: usize = 64; // Reserved for known guests so strangers cannot shut out your devices.
const FAR: usize = 96; // For guests outside this home. Half are only for people who've been invited.
const SMALL: u64 = 1 << 10; // Maximum size of a reading position.
const PATIENCE: Duration = Duration::from_secs(15);
/// From coming in to the end of the first question. A stranger can't hold a place longer than this.
const FIRST: Duration = Duration::from_secs(10);

/// One guest's place at the door. It's given back however they leave.
struct Guest<'a> {
    site: &'a Site,
    who: IpAddr,
    seat: Seat,
    shown: bool,
    /// They came from outside this home, through a router or a helper.
    far: bool,
}
impl Guest<'_> {
    /// They've shown they're one of us.
    fn known(&mut self) {
        if !self.shown {
            lock(self.site.door(self.far)).known(self.who, self.seat);
            (self.seat, self.shown) = (Seat::Known, true);
        }
    }
}
impl Drop for Guest<'_> {
    fn drop(&mut self) {
        let mut door = lock(self.site.door(self.far));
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
    /// The places for people outside this home. However many call, they can't take one from anybody near.
    far: Mutex<Door>,
    guests: Mutex<Guests>,
    day: Mutex<Option<Day>>,
    turns: Turns,
    pub(crate) desk: Desk,
    pub(crate) pass: Pass,
}
impl Site {
    fn door(&self, far: bool) -> &Mutex<Door> {
        if far { &self.far } else { &self.door }
    }
    /// Somebody called. They're answered on a thread of their own, or told at once that there's no place.
    pub(crate) fn let_in(self: &Arc<Self>, mut s: TcpStream, who: IpAddr, far: bool) {
        let Some(seat) = lock(self.door(far)).enter(who) else {
            let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
            let _ = s.write_all(Refusal::Busy.reply().as_bytes());
            return;
        };
        // Counted from here, so nobody who's just come in is forgotten.
        self.desk.enter();
        let site = self.clone();
        thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                serve(&site, s, Guest { site: &site, who, seat, shown: false, far }, site.desk.guest())
            }));
        });
    }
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
}

fn serve(site: &Site, s: TcpStream, who: Guest<'_>, guest: Busy<'_>) -> R<()> {
    let mut s = Timed::new(s, PATIENCE)?;
    s.give(FIRST);
    if s.first()? == Some(tls::HELLO) {
        let (mut s, secret) = tls::answer(s, &site.private)?;
        return Ok(talk(site, who, Some(secret), &mut s, guest)?);
    }
    // From outside, nothing is said in the open. Not even no.
    if who.far {
        return Ok(());
    }
    Ok(talk(site, who, None, &mut s, guest)?)
}
/// Answers one guest until they've had enough. `line` is what only the two ends of a private line know.
///
/// Until we know who it is, every answer is the same few bytes, whatever they asked and however they asked it. So a
/// stranger can't learn whose ferry this is, what's on it, or what state it's in.
fn talk(site: &Site, mut at: Guest<'_>, line: Option<Print>, s: &mut impl Wire, guest: Busy<'_>) -> io::Result<()> {
    let (mut kept, mut note, mut guest, mut way) = (vec![], None, Some(guest), None);
    let (mut meeting, mut seat) = (None, community::Seat::default());
    let from = From::new(at.far, at.who);
    loop {
        // The first question is timed from when they came in. Each one after that gets time of its own.
        if guest.is_none() {
            s.give(PATIENCE);
        }
        let (heard, caller) = match listen(s, &mut kept) {
            Ok(Some(head)) => {
                // Another reading app has a password of its own, and only ever gets the catalogue and your place. It can't speak over a private
                // line, so it's never heard from outside this home. There, everybody between could read the password.
                if line.is_none()
                    && !at.far
                    && let Some(asked) = apps::asked(site, &head)
                {
                    s.give(PATIENCE);
                    if crate::disk::sharing(&site.home).is_err() {
                        return s.write_all(Refusal::Busy.reply().as_bytes());
                    }
                    at.known();
                    let _busy = guest.take().unwrap_or_else(|| site.desk.start());
                    asked.answer(site, s, who, &mut kept)?;
                    if !asked.stay() || site.desk.leaving() {
                        return Ok(());
                    }
                    continue;
                }
                owner::who(site, &head, from, line, &mut way)
            }
            Ok(None) => return Ok(()),
            Err(no) => (Err(no), invite::asking(site, line, None, &mut way, from)),
        };
        s.give(PATIENCE);
        // A device being paired by a typed code isn't anybody yet, so it's heard before the rules send strangers away.
        // The code is short, so nobody outside this home may try one.
        if let (Some(line), Ok(asked), false) = (line, &heard, at.far)
            && let Some(thing @ (Thing::Meet(_) | Thing::Met(_))) = asked.thing
        {
            let said = site.with(|s| typed::answer(s, &site.home, site.key.public(), line, asked, &mut meeting));
            if let Some(said) = said.inspect_err(|e| eprintln!("ferry: {e}")).ok().flatten() {
                let (head, _) = http::reply(asked, thing, "application/octet-stream", said.len() as u64, &[]);
                s.write_all(&[head.as_bytes(), &said].concat())?;
                if !asked.stay || site.desk.leaving() {
                    return Ok(());
                }
                continue;
            }
        }
        let asked = match http::admit(heard, caller) {
            Ok(asked) => asked,
            Err(no) => return s.write_all(no.reply().as_bytes()),
        };
        if !(site.pass.app && caller == Caller::Owner) && crate::disk::sharing(&site.home).is_err() {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
        // A member whose invitation has ended only hears that, so they get no better place than anybody.
        if way.as_ref().is_some_and(|way| match way.caller {
            Caller::Mine | Caller::Guest => true,
            Caller::Member => way.scope.is_some(),
            _ => false,
        }) {
            at.known();
        }
        // Everybody a helper lets through would look like one person, so outside it's the invitation that's counted.
        let who = way.as_ref().filter(|_| at.far).map_or(at.who, |way| outside::stand_in(way.key().as_bytes()));
        // Between two questions they aren't being served, so nobody waits for them.
        let _busy = guest.take().unwrap_or_else(|| site.desk.start());
        // Your own devices aren't guests, so they don't wait for a pause to end or count towards a limit.
        if let Some(secret) = line {
            let given = |size| given(s, &mut kept, size, PATIENCE);
            let ours = match way.as_ref().filter(|way| way.caller == Caller::Member) {
                Some(way) => community::answer(&site.home, &asked, way, secret, &mut seat, given),
                None => site.with(|shelf| devices::answer(shelf, &site.home, &asked, caller, &mut note, given)),
            };
            if let (Some(thing), Some(said)) =
                (asked.thing, ours.inspect_err(|e| eprintln!("ferry: {e}")).ok().flatten())
            {
                let (head, from) = http::device_reply(&asked, thing, caller, said.len() as u64);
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
            let taken =
                given(s, &mut kept, size, PATIENCE).and_then(|raw| site.with(|shelf| reading::placed(shelf, &raw)));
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
                    crate::given::limited(site, who, thing, scope, asked.only_head)
                }
                _ => {
                    let reader = if asked.sees_all(caller) { Reader::You } else { Reader::Guest(who) };
                    answer(site, reader, thing, &asked.after, asked.only_head)
                }
            };
            Some((thing, found.inspect_err(|e| eprintln!("ferry: {e}")).ok()??))
        });
        if matches!(found, Some((_, (Body::Busy, _)))) {
            return s.write_all(Refusal::Busy.reply().as_bytes());
        }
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
        far: Mutex::new(Door::new(FAR, EACH, FEW, FAR / 2)),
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
    if listener.local_addr().is_ok_and(|at| !at.ip().is_loopback()) {
        outside::start(&site);
    }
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
    for s in std::iter::from_fn(next).take_while(|_| site.pass.lets_in()) {
        let Ok(s) = s else {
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
        site.let_in(s, who, false);
    }
}
