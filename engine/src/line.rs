//! One open line to another ferry, kept open between pages.
use crate::R;
use ferry_core::{
    Fault,
    http::{self, Thing},
};
use std::{
    fmt,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(20);
/// Somebody who's gone shouldn't hold up everybody else.
const RING: Duration = Duration::from_secs(5);

/// Where bytes go as they arrive, so nothing is lost if the line drops halfway.
pub(crate) trait Fill {
    /// How many are here already.
    fn size(&self) -> u64;
    /// Starts again from nothing.
    fn empty(&mut self) -> R<()>;
    /// The next few.
    fn add(&mut self, some: &[u8]) -> R<()>;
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
    /// We couldn't save it.
    Disk(String),
}
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stop::Held => "it's paused",
            Stop::Slow => "somebody else is quicker",
            Stop::Missing => "it doesn't have that",
            Stop::Disk(why) => why,
        })
    }
}
impl std::error::Error for Stop {}

/// Nothing came for a whole [`PATIENCE`]. Asking the same person again straight away would only take as long again.
fn quiet(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

pub(crate) struct Line {
    host: String,
    on: Option<BufReader<TcpStream>>,
    /// Whether they picked up last time, even if they said no.
    picked_up: bool,
}
impl Line {
    pub(crate) fn new(host: &str) -> Line {
        Line { host: host.into(), on: None, picked_up: true }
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
    fn ask(&mut self, thing: Thing, most: u64, to: &mut dyn Fill) -> R<()> {
        // Only a line that finished cleanly is put back.
        let mut s = match self.on.take() {
            Some(s) => s,
            None => self.open()?,
        };
        let from = to.size();
        s.get_mut().write_all(http::ask(thing, &self.host, from).as_bytes())?;
        let mut head = vec![];
        while http::end(&head, head.len().saturating_sub(4)).is_none() {
            let left = (http::HEAD + 1).saturating_sub(head.len());
            if s.by_ref().take(left as u64).read_until(b'\n', &mut head)? == 0 {
                return Err("it hung up".into());
            }
        }
        let (start, long) = http::answer(&head, from, most)?.ok_or(Stop::Missing)?;
        if start != from {
            to.empty()?;
        }
        let mut left = long;
        while left > 0 {
            let some = s.fill_buf()?;
            let some = some.get(..some.len().min(usize::try_from(left).unwrap_or(usize::MAX))).ok_or(Fault::Damaged)?;
            if some.is_empty() {
                return Err("it hung up".into());
            }
            to.add(some)?;
            let n = some.len();
            s.consume(n);
            left -= n as u64;
        }
        self.on = Some(s);
        Ok(())
    }
    pub(crate) fn answers(&self) -> bool {
        self.picked_up
    }
    fn open(&mut self) -> R<BufReader<TcpStream>> {
        self.picked_up = false;
        let mut last = None;
        let reach = |at| TcpStream::connect_timeout(&at, RING).map_err(|e| last = Some(e)).ok();
        let s = self.host.to_socket_addrs()?.find_map(reach);
        let s = s.ok_or_else(|| {
            last.map_or("that address doesn't lead anywhere".into(), |e| format!("can't reach {}: {e}", self.host))
        })?;
        self.picked_up = true;
        s.set_read_timeout(Some(PATIENCE))?;
        s.set_write_timeout(Some(PATIENCE))?;
        s.set_nodelay(true)?;
        Ok(BufReader::with_capacity(64 << 10, s))
    }
}
