//! Helps homes that nobody can call. Anybody can run one, on a computer people can reach, for people they give a link to.
//!
//! Each home gets a port of its own here, and it's the same one next time. Whoever calls it is joined to that home, byte for
//! byte. What goes by is sealed between the two of them, so a helper can't read it, change it or pretend to be either. It
//! never calls anybody, so it can't be used to reach something else, and it writes down nothing about who called.
use super::{Door, called::hear, random};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::my_address,
    disk,
    invite::{SCHEME, has_port},
    line::Place,
    tls,
    way::Way,
    wire::{Timed, Wire},
};
use ferry_core::{
    Print, PublicKey, SecretKey,
    http::{self, Caller},
};
use ferry_integrations::outside::{BACK, Frame, back, ticket};
use serde_json::json;
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{IpAddr, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc::{RecvTimeoutError, Sender, SyncSender, channel, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

mod places;
use places::{Count, One, port_for, secret};

const PORT: u16 = 7070;
/// How many homes, unless they say.
const HOMES: u16 = 32;
const MOST: u16 = 512;
/// How often to ask whether a home is still there.
const STILL: Duration = Duration::from_secs(20);
/// How long anybody has to say what they want, and a home to answer or to call back.
const SOON: Duration = Duration::from_secs(10);
/// How long a line stays with nothing on it.
const IDLE: Duration = Duration::from_secs(60);
/// Callers in all, for one home, and from one address. And how many may be saying who they are.
const CALLERS: usize = 256;
const EACH_HOME: usize = 64;
const EACH: usize = 32;
const NEW: usize = 64;

pub(crate) const HELPER: Action = Action {
    name: "helper",
    says: "Help friends whose router won't let anybody in. Run it on a computer other homes can reach. It can't see what it passes on",
    needs: &[
        may("port", Kind::Number, "Where homes call. 7070 unless you say. Each home gets one of the ports after it"),
        may("homes", Kind::Number, "How many homes to help. 32 unless you say"),
        may("at", Kind::Text, "This computer's address on the internet, if it isn't the one it thinks"),
        may("new", Kind::Yes, "Make a new link. The old one stops working"),
    ],
    does: Does::Stays,
    run: helper,
};

/// Reads a helper's link. Like every link with a secret in it, it has to be exactly this.
pub(super) fn read(link: &str) -> R<Place> {
    let found = || {
        let (host, rest) = link.strip_prefix(SCHEME)?.split_once("/?help=")?;
        let (secret, key) = rest.split_once('#')?;
        let by = PublicKey::read(key)?;
        let way = Way::from_link(Caller::Guest, Print::read(secret)?);
        (has_port(host) && http::welcome(host, false)).then(|| Place {
            host: host.into(),
            fallback: None,
            by,
            lock: 0,
            plain: false,
            way: Some(way),
        })
    };
    Ok(found().ok_or("That isn't a helper's link. It starts with ferry:// and comes from `ferry helper`")?)
}

fn helper(a: &Asked) -> R<Answer> {
    let port = u16::try_from(a.number("port").unwrap_or(PORT.into())).map_err(|_| "a port is a number up to 65535")?;
    let homes = a.number("homes").unwrap_or(HOMES.into()).clamp(1, MOST.into()) as u16;
    let at = match a.text("at") {
        Some(at) if http::welcome(at, false) && !at.contains(':') => at.to_string(),
        Some(_) => return Err("`at` is an address, like 203.0.113.5".into()),
        None => my_address().ok_or("This computer isn't on a network")?,
    };
    disk::make(a.home)?;
    let secret = secret(a.home, a.yes("new"))?;
    let key = disk::key(a.home)?;
    let name = key.public();
    let port = run(a.home.to_path_buf(), key, secret, port, homes)?;
    let link = format!("{SCHEME}{at}:{port}/?help={secret}#{name}");
    let last = port.saturating_add(homes);
    let text = format!(
        "Give this to people you want to help, and to nobody else:\n  ferry outside --helper '{link}' FOLDER\n\nThey and the \
         people they invite have to be able to reach ports {port} to {last} at {at}. You'll see their addresses and how much \
         goes by, and never what it is. It uses your connection, both ways. Leave this running."
    );
    Ok(Answer { stay: true, ..Answer::new(json!({ "link": link, "port": port, "last": last }), text) })
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Helper {
    home: PathBuf,
    key: SecretKey,
    way: Way,
    private: Arc<rustls::ServerConfig>,
    first: u16,
    homes: u16,
    /// Mixed into what a home is told about a caller, so it can tell two apart and not say who they are.
    salt: [u8; 32],
    /// Who's waiting for a home to call back, by the ticket it has to bring.
    waiting: Mutex<HashMap<[u8; 32], Sender<TcpStream>>>,
    /// The line each home has now. A home that comes back takes its place from the line it had before.
    here: Mutex<HashMap<Print, Arc<()>>>,
    new: Arc<Count>,
    callers: Arc<Count>,
}
/// Starts helping, and says at which port.
fn run(home: PathBuf, key: SecretKey, secret: Print, port: u16, homes: u16) -> R<u16> {
    let listener = std::net::TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("I can't use port {port}: {e}. Try --port"))?;
    let first = listener.local_addr()?.port();
    if first.checked_add(homes).is_none() {
        return Err("Those ports go past 65535. Choose a lower one with --port".into());
    }
    let helper = Arc::new(Helper {
        home,
        key,
        way: Way::from_link(Caller::Guest, secret),
        private: tls::server()?,
        first,
        homes,
        salt: random()?,
        waiting: Mutex::default(),
        here: Mutex::default(),
        new: Arc::default(),
        callers: Arc::default(),
    });
    thread::spawn(move || {
        loop {
            let Ok((s, who)) = listener.accept() else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            // Somebody who hasn't shown who they are holds a place for a few seconds at most.
            let Some(one) = helper.new.one(who.ip(), NEW, EACH) else { continue };
            let helper = helper.clone();
            thread::spawn(move || drop(hello(&helper, s, one)));
        }
    });
    Ok(first)
}
/// A home that wants a place, or one that's calling back for somebody.
fn hello(helper: &Arc<Helper>, s: TcpStream, one: One) -> R<()> {
    let raw = s.try_clone()?;
    let mut s = Timed::new(s, SOON)?;
    s.give(SOON);
    let first = s.first()?;
    if first == Some(tls::HELLO) {
        return home(helper, s, &raw, one);
    }
    if first == BACK.first().copied() {
        let mut raw = back([0; 32]);
        s.read_exact(&mut raw)?;
        let to = ticket(&raw).and_then(|ticket| lock(&helper.waiting).remove(&ticket));
        if let Some(to) = to {
            let _ = to.send(s.back());
        }
    }
    Ok(())
}
fn home(helper: &Arc<Helper>, s: Timed, raw: &TcpStream, one: One) -> R<()> {
    let (mut s, line) = tls::answer(s, &helper.private)?;
    let mut proof = [0; 32];
    s.read_exact(&mut proof)?;
    // Nothing is said to a stranger, not even who we are.
    if !helper.way.proved(helper.key.public(), line, Print::from_bytes(proof)) {
        return Ok(());
    }
    let signed = tls::prove(line, &helper.key)?;
    s.write_all(&[&u16::try_from(signed.len())?.to_be_bytes(), &signed[..]].concat())?;
    let Frame::Join(secret) = hear(&mut s, SOON)? else { return Ok(()) };
    drop(one);
    let who = Print::of(&secret);
    let turn = Arc::new(());
    lock(&helper.here).insert(who, turn.clone());
    let done = keep(helper, &mut s, raw, who, &turn);
    let mut here = lock(&helper.here);
    if here.get(&who).is_some_and(|now| Arc::ptr_eq(now, &turn)) {
        here.remove(&who);
    }
    done
}
/// A home only speaks when it's asked, so anything from it now means it's leaving.
fn gone(raw: &TcpStream) -> std::io::Result<bool> {
    raw.set_nonblocking(true)?;
    let left = !raw.peek(&mut [0]).is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock);
    raw.set_nonblocking(false)?;
    Ok(left)
}
/// Keeps a home's place for as long as it answers. When it doesn't, its port is shut, so whoever calls hears that at once.
fn keep(helper: &Arc<Helper>, s: &mut impl Wire, raw: &TcpStream, who: Print, turn: &Arc<()>) -> R<()> {
    let Some(port) = port_for(&helper.home, who, helper.first, helper.homes)? else {
        return Ok(s.write_all(&Frame::Full.write())?);
    };
    let (ring, rings) = sync_channel(EACH_HOME);
    let began = Instant::now();
    // The line this home had before may take a moment to notice it's been replaced.
    let _door = loop {
        let (mine, ring, count) = (helper.clone(), ring.clone(), Arc::<Count>::default());
        let each = move |s, from: IpAddr| {
            let places = (mine.callers.one(from, CALLERS, EACH), count.one(from, EACH_HOME, EACH));
            if let (Some(all), Some(one)) = places {
                let (mine, ring) = (mine.clone(), ring.clone());
                thread::spawn(move || {
                    let _ = caller(&mine, s, from, &ring);
                    drop((all, one));
                });
            }
        };
        match Door::open(port, each) {
            Ok(door) => break door,
            Err(_) if began.elapsed() < SOON / 2 => thread::sleep(Duration::from_millis(100)),
            Err(_) => return Ok(s.write_all(&Frame::Full.write())?),
        }
    };
    s.write_all(&Frame::Open(port).write())?;
    let mut asked = Instant::now();
    loop {
        if gone(raw)? || lock(&helper.here).get(&who).is_none_or(|now| !Arc::ptr_eq(now, turn)) {
            return Ok(());
        }
        match rings.recv_timeout(Duration::from_secs(1)) {
            Ok(frame) => s.write_all(&Frame::write(&frame))?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if asked.elapsed() >= STILL {
            s.write_all(&Frame::Still.write())?;
            if hear(s, SOON)? != Frame::Here {
                return Ok(());
            }
            asked = Instant::now();
        }
    }
}
/// Somebody called one of the homes. It's asked to call back, and the two are joined.
fn caller(helper: &Helper, s: TcpStream, from: IpAddr, ring: &SyncSender<Frame>) -> R<()> {
    let (ticket, who) = (random()?, Print::of(&[&helper.salt[..], from.to_string().as_bytes()].concat()));
    let (to, back) = channel();
    lock(&helper.waiting).insert(ticket, to);
    let who = who.as_bytes().first_chunk().copied().unwrap_or_default();
    let rung = ring.try_send(Frame::Ring(ticket, who));
    let home = rung.is_ok().then(|| back.recv_timeout(SOON).ok()).flatten();
    lock(&helper.waiting).remove(&ticket);
    if let Some(home) = home {
        join(s, home)?;
    }
    Ok(())
}
/// Passes bytes both ways until both have finished, or nothing has gone either way for a while.
fn join(a: TcpStream, b: TcpStream) -> R<()> {
    let (began, last) = (Instant::now(), Arc::new(AtomicU64::new(0)));
    for s in [&a, &b] {
        s.set_read_timeout(Some(IDLE / 4))?;
        s.set_write_timeout(Some(IDLE))?;
        s.set_nodelay(true)?;
    }
    let (c, d, seen) = (b.try_clone()?, a.try_clone()?, last.clone());
    let other = thread::spawn(move || pass(c, d, began, &seen));
    pass(a, b, began, &last);
    let _ = other.join();
    Ok(())
}
fn pass(mut from: TcpStream, mut to: TcpStream, began: Instant, last: &AtomicU64) {
    use std::{io::ErrorKind, net::Shutdown};
    let mut b = vec![0; 64 << 10];
    loop {
        match from.read(&mut b) {
            // They've said all they're going to, and may still be listening.
            Ok(0) => {
                let _ = to.shutdown(Shutdown::Write);
                return;
            }
            Ok(n) if b.get(..n).is_some_and(|some| to.write_all(some).is_ok()) => {
                last.store(began.elapsed().as_secs(), Ordering::Release);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e)
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                    && began.elapsed().as_secs().saturating_sub(last.load(Ordering::Acquire)) < IDLE.as_secs() => {}
            _ => {
                let _ = (from.shutdown(Shutdown::Both), to.shutdown(Shutdown::Both));
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
