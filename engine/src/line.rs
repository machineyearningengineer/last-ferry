//! One open line to another ferry, kept open between pages.
use crate::{
    R, tls,
    way::Way,
    wire::{Timed, Wire},
};
use ferry_core::{
    Fault, PublicKey, format,
    http::{self, Heard, Thing},
    list::List,
};
use std::{
    fmt,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(20);
/// How often to think again while nothing comes. They may be busy sending to somebody else.
const MOMENT: Duration = Duration::from_secs(1);
/// How long one piece may take, however it dribbles in. It's at most 16 KB, so this is still a very slow line.
const PIECE: Duration = Duration::from_secs(120);
/// Somebody who's gone shouldn't hold up everybody else.
const RING: Duration = Duration::from_secs(5);
/// How long to wait for a place on a ferry that's full.
const QUEUE: Duration = Duration::from_secs(90);

/// Where bytes go as they arrive, so nothing is lost if the line drops halfway.
pub(crate) trait Fill {
    /// How many are here already.
    fn size(&self) -> u64;
    /// Starts again from nothing.
    fn empty(&mut self) -> R<()>;
    /// The next few.
    fn add(&mut self, some: &[u8]) -> R<()>;
    /// Nothing came for a moment. An error stops waiting.
    fn wait(&mut self) -> R<()> {
        Ok(())
    }
}
impl Fill for Vec<u8> {
    fn size(&self) -> u64 {
        self.len() as u64
    }
    fn empty(&mut self) -> R<()> {
        self.clear();
        Ok(())
    }
    fn add(&mut self, some: &[u8]) -> R<()> {
        self.extend_from_slice(some);
        Ok(())
    }
}

/// Why something stopped before it was all here. What did come is kept.
#[derive(Debug)]
pub(crate) enum Stop {
    /// Somebody paused it, so nobody is asked for more.
    Held,
    /// Somebody else would be much quicker.
    Slow,
    /// They answered, and don't have it.
    Missing,
    /// They answered, and have too many guests just now.
    Full,
    /// We couldn't save it.
    Disk(String),
}
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stop::Held => "it's paused",
            Stop::Slow => "somebody else is quicker",
            Stop::Missing => "it doesn't have that",
            Stop::Full => "it may be busy, or it isn't a ferry",
            Stop::Disk(why) => why,
        })
    }
}
impl std::error::Error for Stop {}

/// Nothing came for a whole [`PATIENCE`]. Asking the same person again straight away would only take as long again.
fn quiet(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

/// Where a ferry is, and who it has to be.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Place {
    pub(crate) host: String,
    pub(crate) by: PublicKey,
    /// The newest of their keys we've seen. An older one isn't good enough any more.
    pub(crate) lock: u8,
    /// It's only files on a server, so there's nobody to open a private line with. Its link says so.
    pub(crate) plain: bool,
    /// What we come in with. Nothing, if anybody may come.
    pub(crate) way: Option<Way>,
}
impl Place {
    /// How to write it down. What lets us in is never in it.
    pub(crate) fn link(&self) -> String {
        format!("http://{}/{}#{}", self.host, if self.plain { "?plain" } else { "" }, self.by)
    }
}
type Open = BufReader<Box<dyn Wire + Send>>;

pub(crate) struct Line {
    to: Place,
    on: Option<Open>,
    /// Whether they picked up last time, even if they said no.
    picked_up: bool,
}
impl Line {
    pub(crate) fn new(to: Place) -> Line {
        Line { to, on: None, picked_up: true }
    }
    /// Opens it. If they're full, this waits for a place. Each wait is longer than the last, and nobody else's is as long,
    /// so people who were turned away together don't all come back together.
    pub(crate) fn wait_for_a_place(&mut self, say: &dyn Fn(&str)) -> R<()> {
        let (began, mut pause) = (Instant::now(), 250);
        loop {
            match self.open() {
                Err(e) if matches!(e.downcast_ref(), Some(Stop::Full)) && began.elapsed() < QUEUE => {
                    if pause == 250 {
                        say("They’re busy just now. Waiting for a place");
                    }
                    thread::sleep(Duration::from_millis(pause / 2 + getrandom::u64()? % pause));
                    pause = (pause * 2).min(8000);
                }
                got => {
                    self.on = Some(got?);
                    return Ok(());
                }
            }
        }
    }
    /// The whole place must match, including the invitation and the newest key we know.
    pub(crate) fn to(&self, place: &Place) -> bool {
        self.to == *place
    }
    /// Whether it's open, with nothing on it.
    pub(crate) fn ready(&self) -> bool {
        self.on.is_some()
    }
    /// Asks for something small, and never takes more than `most` bytes.
    pub(crate) fn get(&mut self, thing: Thing, most: u64) -> R<Vec<u8>> {
        let mut all = vec![];
        self.carry_on(thing, most, &mut all)?;
        Ok(all)
    }
    /// Asks for the rest of something, from the byte we got to. A line that was already open may have gone quiet, so
    /// it's opened again, once.
    pub(crate) fn carry_on(&mut self, thing: Thing, most: u64, to: &mut dyn Fill) -> R<()> {
        let kept = self.on.is_some();
        match self.ask(thing, most, to) {
            Err(e) if e.is::<Stop>() => Err(e),
            Err(e) if e.downcast_ref().is_some_and(quiet) => Err("it stopped answering".into()),
            Err(_) if kept => {
                // Somebody's shelf may have changed since. A page never does.
                if !thing.forever() {
                    to.empty()?;
                }
                self.ask(thing, most, to)
            }
            got => got,
        }
    }
    /// Gives another ferry of yours what's new, and waits until it's written down there.
    pub(crate) fn give(&mut self, thing: Thing, what: &[u8]) -> R<()> {
        let mut s = self.on.take().map_or_else(|| self.open(), Ok)?;
        s.get_mut().give(PIECE);
        s.get_mut().write_all(http::give(thing, &self.to.host, what.len() as u64).as_bytes())?;
        s.get_mut().write_all(what)?;
        self.hear(&mut s, 0, 0, &mut vec![], true)?;
        self.on = Some(s);
        Ok(())
    }
    fn ask(&mut self, thing: Thing, most: u64, to: &mut dyn Fill) -> R<()> {
        // Only a line that finished cleanly is put back.
        let mut s = match self.on.take() {
            Some(s) => s,
            None => self.open()?,
        };
        self.over(&mut s, thing, most, to, true)?;
        self.on = Some(s);
        Ok(())
    }
    /// `long` is whether each piece gets its own time, or all of it has to come in the time that's left.
    fn over(&self, s: &mut Open, thing: Thing, most: u64, to: &mut dyn Fill, long: bool) -> R<()> {
        let from = to.size();
        if long {
            s.get_mut().give(PIECE);
        }
        s.get_mut().write_all(http::ask(thing, &self.to.host, from).as_bytes())?;
        self.hear(s, from, most, to, long)
    }
    fn hear(&self, s: &mut Open, from: u64, most: u64, to: &mut dyn Fill, long: bool) -> R<()> {
        let more = |s: &mut Open| {
            if long {
                s.get_mut().give(PIECE)
            }
        };
        let mut head = vec![];
        let mut heard = Instant::now();
        // Whether to go on after a moment with nothing in it. The proof that begins a private line is waited for once.
        let wait = |e: io::Error, heard: Instant, to: &mut dyn Fill| -> R<()> {
            let again = long && e.kind() == io::ErrorKind::WouldBlock && heard.elapsed() < PATIENCE;
            if again { to.wait() } else { Err(e.into()) }
        };
        while http::end(&head, head.len().saturating_sub(4)).is_none() {
            let left = (http::HEAD + 1).saturating_sub(head.len());
            match s.by_ref().take(left as u64).read_until(b'\n', &mut head) {
                Ok(0) => return Err("it hung up".into()),
                Ok(_) => heard = Instant::now(),
                Err(e) => wait(e, heard, to)?,
            }
        }
        let (start, size) = match http::answer(&head, from, most)? {
            Heard::Here(start, size) => (start, size),
            Heard::Full => return Err(Stop::Full.into()),
            Heard::Missing => return Err(Stop::Missing.into()),
        };
        if start != from {
            to.empty()?;
        }
        let mut left = size;
        while left > 0 {
            more(s);
            let some = match s.fill_buf() {
                Err(e) => {
                    wait(e, heard, to)?;
                    continue;
                }
                Ok(some) => some,
            };
            heard = Instant::now();
            let some = some.get(..some.len().min(usize::try_from(left).unwrap_or(usize::MAX))).ok_or(Fault::Damaged)?;
            if some.is_empty() {
                return Err("it hung up".into());
            }
            to.add(some)?;
            let n = some.len();
            s.consume(n);
            left -= n as u64;
        }
        Ok(())
    }
    pub(crate) fn answers(&self) -> bool {
        self.picked_up
    }
    /// We go first, with something only they could have given us that says nothing to anybody else. Then nothing is asked for
    /// until they've proved who they are, so a stranger in the middle doesn't learn what you want.
    fn open(&mut self) -> R<Open> {
        self.picked_up = false;
        let mut last = None;
        let reach = |at| TcpStream::connect_timeout(&at, RING).map_err(|e| last = Some(e)).ok();
        let s = self.to.host.to_socket_addrs()?.find_map(reach);
        let s = s.ok_or_else(|| match last {
            None => "that address doesn't lead anywhere".into(),
            // A computer that's on says no straight away. Silence is one that's off, or a firewall.
            Some(e) if e.kind() == io::ErrorKind::TimedOut => {
                format!("nothing answered at {}. It may be off, or its firewall may not let Ferry in", self.to.host)
            }
            Some(e) => format!("can't reach {}: {e}", self.to.host),
        })?;
        // Somebody with no room may be gone before we've said a word.
        let s = Timed::new(s, PATIENCE).map_err(|_| Stop::Full).inspect_err(|_| self.picked_up = true)?;
        let wrap = |s| BufReader::with_capacity(64 << 10, s);
        let mut open = if self.to.plain {
            wrap(Box::new(s) as Box<dyn Wire + Send>)
        } else {
            let (s, secret) =
                tls::call(s).inspect_err(|e| self.picked_up = matches!(e.downcast_ref(), Some(Stop::Full)))?;
            let (mut s, mut raw) = (wrap(Box::new(s)), vec![]);
            let proof = self.to.way.as_ref().map(|way| way.prove(self.to.by, secret)).transpose()?;
            let asked = self.over(&mut s, Thing::Line(proof), format::Line::MOST, &mut raw, false);
            asked.map_err(|e| match e.downcast_ref() {
                Some(Stop::Missing) => Way::refused(self.to.way.as_ref()).into(),
                _ => e,
            })?;
            tls::proved(&raw, secret, &self.to)?;
            s
        };
        open.get_mut().hush(MOMENT);
        self.picked_up = true;
        Ok(open)
    }
}
