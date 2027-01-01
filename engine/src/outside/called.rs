//! A home that uses a helper. It keeps one private line open to it, and calls back whenever somebody's there.
//!
//! The helper only learns this home's address, a secret made up for this shelf, and how many bytes go by. It never learns
//! which shelf it is. What a caller says to us is sealed between them and us, and they still have to show an invitation.
use super::{Now, stand_in};
use crate::{
    R,
    line::{Place, dial},
    share::Site,
    tls,
    wire::{Timed, Wire},
};
use ferry_core::Print;
use ferry_integrations::outside::{Frame, SIZE, back};
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// A helper says something at least every [`super::helper::STILL`]. After this long it's gone.
const QUIET: Duration = Duration::from_secs(50);
/// How long to prove who we both are.
const HELLO: Duration = Duration::from_secs(10);
/// The most a signature can be.
const SIGNED: u16 = 16 << 10;
/// How many to call back at once. A helper can't make us call for more.
const CALLS: usize = 32;
/// The longest wait before trying a helper again.
const LATER: Duration = Duration::from_secs(60);

/// What's so now, and the line, so it can be hung up from outside.
struct Shared {
    on: AtomicBool,
    now: Mutex<(Now, Option<String>)>,
    line: Mutex<Option<TcpStream>>,
    calls: AtomicUsize,
}
impl Shared {
    fn say(&self, what: Now, at: Option<String>) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = (what, at);
    }
    fn on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }
}
/// A place at a helper, until it's dropped.
pub(super) struct Kept(Arc<Shared>);
impl Drop for Kept {
    fn drop(&mut self) {
        self.0.on.store(false, Ordering::Release);
        if let Some(line) = self.0.line.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            let _ = line.shutdown(Shutdown::Both);
        }
    }
}
impl Kept {
    pub(super) fn now(&self) -> (Now, Option<String>) {
        self.0.now.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
    pub(super) fn start(site: Weak<Site>, helper: Place, place: Print) -> Kept {
        let shared = Arc::new(Shared {
            on: AtomicBool::new(true),
            now: Mutex::new((Now::Looking, None)),
            line: Mutex::default(),
            calls: AtomicUsize::new(0),
        });
        let mine = shared.clone();
        thread::spawn(move || {
            let mut wait = Duration::from_secs(1);
            while mine.on() && site.strong_count() > 0 {
                let began = Instant::now();
                let why = match session(&mine, &site, &helper, place) {
                    Ok(why) => why,
                    Err(e) if e.is::<Wrong>() => Now::HelperNo,
                    Err(_) => Now::HelperAway,
                };
                mine.say(why, None);
                // One that had been working for a while is probably only starting again.
                wait = if began.elapsed() > LATER { Duration::from_secs(1) } else { (wait * 2).min(LATER) };
                let until = Instant::now() + wait;
                while mine.on() && Instant::now() < until {
                    thread::sleep(Duration::from_millis(200));
                }
            }
        });
        Kept(shared)
    }
}
/// Whoever answered isn't our helper, or it doesn't know us any more.
#[derive(Debug)]
struct Wrong;
impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("that isn't the helper in the link, or the link has ended")
    }
}
impl std::error::Error for Wrong {}

pub(super) fn hear(s: &mut (impl Wire + ?Sized), within: Duration) -> R<Frame> {
    let mut raw = [0; SIZE];
    s.give(within);
    s.read_exact(&mut raw)?;
    Ok(Frame::read(&raw).ok_or("that isn't anything a helper says")?)
}
fn session(mine: &Arc<Shared>, site: &Weak<Site>, helper: &Place, place: Print) -> R<Now> {
    let s = dial(&helper.host)?;
    *mine.line.lock().unwrap_or_else(PoisonError::into_inner) = Some(s.try_clone()?);
    if !mine.on() {
        return Ok(Now::Looking);
    }
    let mut s = Timed::new(s, QUIET)?;
    s.give(HELLO);
    let (mut s, line) = tls::call(s)?;
    // We go first, with something that says nothing to anybody else. Our place is only told to the helper in the link.
    let way = helper.way.as_ref().ok_or("that isn't a helper's link")?;
    s.write_all(way.prove(helper.by, line)?.as_bytes())?;
    let mut size = [0; 2];
    s.give(HELLO);
    s.read_exact(&mut size).map_err(|_| Wrong)?;
    let size = Some(u16::from_be_bytes(size)).filter(|size| *size <= SIGNED).ok_or(Wrong)?;
    let mut raw = vec![0; size.into()];
    s.read_exact(&mut raw)?;
    tls::proved(&raw, line, helper).map_err(|_| Wrong)?;
    s.write_all(&Frame::Join(*place.as_bytes()).write())?;
    let host = helper.host.rsplit_once(':').map_or("", |(host, _)| host);
    match hear(&mut s, HELLO)? {
        Frame::Open(port) => mine.say(Now::Helper, Some(format!("{host}:{port}"))),
        Frame::Full => return Ok(Now::HelperFull),
        _ => return Err("that isn't anything a helper says".into()),
    }
    while mine.on() {
        match hear(&mut s, QUIET)? {
            Frame::Still => s.write_all(&Frame::Here.write())?,
            Frame::Ring(ticket, who) => call_back(mine, site, &helper.host, ticket, who),
            _ => return Err("that isn't anything a helper says".into()),
        }
    }
    Ok(Now::Looking)
}
/// On a thread of its own, so the helper still hears from us.
fn call_back(mine: &Arc<Shared>, site: &Weak<Site>, host: &str, ticket: [u8; 32], who: [u8; 16]) {
    if mine.calls.fetch_add(1, Ordering::AcqRel) >= CALLS {
        mine.calls.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    let (mine, site, host) = (mine.clone(), site.clone(), host.to_string());
    thread::spawn(move || {
        let called = dial(&host).and_then(|mut s| {
            s.set_write_timeout(Some(HELLO))?;
            s.write_all(&back(ticket))?;
            Ok(s)
        });
        mine.calls.fetch_sub(1, Ordering::AcqRel);
        if let (Ok(s), Some(site)) = (called, site.upgrade().filter(|_| mine.on())) {
            site.let_in(s, stand_in(&who), true);
        }
    });
}
