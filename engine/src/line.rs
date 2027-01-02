//! One open line to another ferry, kept open between pages.
use crate::{
    R, tls,
    way::Way,
    wire::{Timed, Wire},
};
use ferry_core::{
    Fault, Print, PublicKey, format,
    http::{self, Caller, Heard, Thing},
    list::List,
};
use std::{
    collections::VecDeque,
    fmt,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    thread,
    time::{Duration, Instant},
};

mod batch;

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
    /// Nothing came for a moment. Until the first byte of the reply, pass when the wait began.
    fn wait(&mut self, _unanswered: Option<Instant>) -> R<()> {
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
    /// They have it, and nobody here is waiting for it, so they'd rather not pay to send it now.
    Later,
    /// The connection went quiet, even though another line to them may still be working.
    Quiet,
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
            Stop::Later => {
                "That device is on a connection that costs something. This comes once it isn’t, or if you open it"
            }
            Stop::Quiet => "it stopped answering",
            Stop::Disk(why) => why,
        })
    }
}
impl std::error::Error for Stop {}

/// The read timed out. Only a batch gets another try, in case the peer expects one question at a time.
pub(crate) fn quiet(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

/// Where a ferry is, and who it has to be.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Place {
    pub(crate) host: String,
    /// Explicit second address, scoped to one invitation.
    pub(crate) fallback: Option<String>,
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
pub(crate) fn dial(host: &str) -> R<TcpStream> {
    let mut last = None;
    let reach = |at| TcpStream::connect_timeout(&at, RING).map_err(|e| last = Some(e)).ok();
    let s = host.to_socket_addrs()?.find_map(reach);
    Ok(s.ok_or_else(|| match last {
        None => "that address doesn't lead anywhere".into(),
        // A computer that's on says no straight away. Silence is one that's off, or a firewall.
        Some(e) if e.kind() == io::ErrorKind::TimedOut => {
            format!("nothing answered at {}. It may be off, or its firewall may not let Ferry in", host)
        }
        Some(e) => format!("can't reach {}: {e}", host),
    })?)
}
type Open = BufReader<Box<dyn Wire + Send>>;

pub(crate) struct Line {
    to: Place,
    on: Option<Open>,
    /// Files already asked for on this connection, in reply order.
    asked: VecDeque<Print>,
    /// After a silent batch, ask one at a time for the rest of this copy or listing.
    serial: bool,
    /// Nobody is waiting for what's asked now, so one of your devices may say "later".
    pub(crate) idle: bool,
    /// Whether they picked up last time, even if they said no.
    picked_up: bool,
    pub(crate) dial_failed: bool,
    pub(crate) compact_push: bool,
}
impl Line {
    pub(crate) fn new(to: Place) -> Line {
        Line {
            to,
            on: None,
            asked: VecDeque::new(),
            serial: false,
            idle: false,
            picked_up: true,
            dial_failed: false,
            compact_push: false,
        }
    }
    /// Opens it. If they're full, this waits for a place. Each wait is longer than the last, and nobody else's is as long,
    /// so people who were turned away together don't all come back together.
    pub(crate) fn wait_for_a_place(&mut self, say: &dyn Fn(&str), fallback: Option<&str>) -> R<Place> {
        self.to.fallback = fallback.map(String::from);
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
                    self.asked.clear();
                    self.on = Some(got?);
                    return Ok(self.to.clone());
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
        // A different request or a range restart can't use the replies already on the line.
        if self.asked.front().is_some_and(|&p| thing != Thing::File(p) || to.size() != 0) {
            self.discard_pending();
        }
        let batched = !self.asked.is_empty();
        match self.ask(thing, most, to) {
            Err(e) if kept && !e.is::<Stop>() => {
                if e.downcast_ref().is_some_and(quiet) {
                    if !batched {
                        return Err(Stop::Quiet.into());
                    }
                    self.serial = true;
                }
                // Somebody's shelf may have changed since. A page never does.
                if !thing.forever() {
                    to.empty()?;
                }
                self.ask(thing, most, to)
            }
            got => got,
        }
        .map_err(|e| if e.downcast_ref().is_some_and(quiet) { Stop::Quiet.into() } else { e })
    }
    /// An unread reply or part of one must never be mistaken for the next answer.
    fn discard_pending(&mut self) {
        if !self.asked.is_empty() {
            self.asked.clear();
            self.on = None;
        }
    }
    /// Gives another ferry of yours what's new, and waits until it's written down there.
    pub(crate) fn give(&mut self, thing: Thing, what: &[u8]) -> R<()> {
        self.discard_pending();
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
        let mut s = self.on.take().map_or_else(|| self.open(), Ok)?;
        if self.asked.pop_front().is_some() {
            self.hear(&mut s, 0, most, to, true).inspect_err(|_| self.asked.clear())?;
        } else {
            self.over(&mut s, thing, most, to, true)?;
        }
        self.on = Some(s);
        Ok(())
    }
    /// `long` is whether each piece gets its own time, or all of it has to come in the time that's left.
    fn over(&mut self, s: &mut Open, thing: Thing, most: u64, to: &mut dyn Fill, long: bool) -> R<()> {
        let from = to.size();
        if long {
            s.get_mut().give(PIECE);
        }
        // Only your own devices are told, because nobody else would do anything with it.
        let mine = self.to.way.as_ref().is_some_and(|way| way.caller == Caller::Mine);
        let words = if self.idle && mine { http::ask_idly } else { http::ask };
        s.get_mut().write_all(words(thing, &self.to.host, from).as_bytes())?;
        self.hear(s, from, most, to, long)
    }
    fn hear(&mut self, s: &mut Open, from: u64, most: u64, to: &mut dyn Fill, long: bool) -> R<()> {
        let more = |s: &mut Open| {
            if long {
                s.get_mut().give(PIECE)
            }
        };
        let mut head = vec![];
        let mut heard = Instant::now();
        // Whether to go on after a moment with nothing in it. The proof that begins a private line is waited for once.
        let wait = |e: io::Error, heard: Instant, unanswered: bool, to: &mut dyn Fill| -> R<()> {
            let again = long && e.kind() == io::ErrorKind::WouldBlock && heard.elapsed() < PATIENCE;
            if again { to.wait(unanswered.then_some(heard)) } else { Err(e.into()) }
        };
        while http::end(&head, head.len().saturating_sub(4)).is_none() {
            let left = (http::HEAD + 1).saturating_sub(head.len());
            match s.by_ref().take(left as u64).read_until(b'\n', &mut head) {
                Ok(0) => return Err("it hung up".into()),
                Ok(_) => heard = Instant::now(),
                Err(e) => wait(e, heard, head.is_empty(), to)?,
            }
        }
        let (start, size) = match http::answer(&head, from, most)? {
            Heard::Here(start, size) => (start, size),
            Heard::Full => return Err(Stop::Full.into()),
            Heard::Later => return Err(Stop::Later.into()),
            Heard::Missing => return Err(Stop::Missing.into()),
        };
        self.compact_push = self.to.way.is_some() && !self.to.plain && http::compact_push(&head);
        if start != from {
            to.empty()?;
        }
        let mut left = size;
        while left > 0 {
            more(s);
            let some = match s.fill_buf() {
                Err(e) => {
                    wait(e, heard, false, to)?;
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
        self.compact_push = false;
        self.picked_up = false;
        // Only a failed dial can switch addresses. Connected refusals and verification errors are final.
        self.dial_failed = true;
        let s = match (dial(&self.to.host), &mut self.to.fallback) {
            (Err(_), Some(at)) => {
                let stream = dial(at)?;
                std::mem::swap(&mut self.to.host, at);
                stream
            }
            (result, _) => result?,
        };
        self.dial_failed = false;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn connected(plain: bool) -> R<(Line, TcpStream)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let peer = TcpStream::connect(listener.local_addr()?)?;
        let (client, _) = listener.accept()?;
        let by = PublicKey::read(&"A".repeat(43)).ok_or(Fault::Damaged)?;
        let mut line = Line::new(Place { host: "here".into(), fallback: None, by, lock: 0, plain, way: None });
        line.on = Some(BufReader::new(Box::new(Timed::new(client, MOMENT)?)));
        Ok((line, peer))
    }

    fn silent() -> Open {
        struct Silent;
        impl Read for Silent {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::TimedOut.into())
            }
        }
        impl Write for Silent {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        impl Wire for Silent {
            fn give(&mut self, _: Duration) {}
            fn hush(&mut self, _: Duration) {}
            fn sent(&self) -> u64 {
                0
            }
        }
        BufReader::new(Box::new(Silent))
    }

    #[test]
    fn a_timeout_reaches_the_copy_as_silence_instead_of_a_departure() -> R<()> {
        let (mut line, _peer) = connected(false)?;
        line.on = Some(silent());
        let got = line.get(Thing::Have(Print::of(b"chapter")), 1);
        assert!(matches!(got.err().as_deref().and_then(|e| e.downcast_ref()), Some(Stop::Quiet)));
        assert!(!line.ready());
        Ok(())
    }

    #[test]
    fn silence_after_a_batch_reopens_once_and_keeps_later_lists_serial() -> R<()> {
        let (mut line, _peer) = connected(false)?;
        let files = [Print::of(b"a"), Print::of(b"b")];
        // An invalid address makes any attempt to reopen fail immediately, without dialing out.
        line.to.host = "no port".into();
        line.on = Some(silent());
        line.ahead(&files);
        assert!(line.get(Thing::File(files[0]), 1).is_err());
        assert!(!line.answers() && !line.ready() && line.asked.is_empty());

        line.on = Some(silent());
        line.ahead(&files);
        assert!(line.asked.is_empty());
        let got = line.get(Thing::File(files[1]), 1);
        assert!(matches!(got.err().as_deref().and_then(|e| e.downcast_ref()), Some(Stop::Quiet)));
        Ok(())
    }

    #[test]
    fn lists_are_asked_together_and_read_one_at_a_time() -> R<()> {
        let (mut line, mut peer) = connected(false)?;
        let files = [Print::of(b"a"), Print::of(b"bc")];
        line.ahead(&files);
        let words: String = files.iter().map(|p| http::ask(Thing::File(*p), "here", 0)).collect();
        peer.set_read_timeout(Some(MOMENT))?;
        let mut got = vec![0; words.len()];
        peer.read_exact(&mut got)?;
        assert_eq!(got, words.as_bytes());
        peer.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1\r\n\r\naHTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nbc")?;
        assert_eq!(line.get(Thing::File(files[0]), 1)?, b"a");
        assert_eq!(line.get(Thing::File(files[1]), 2)?, b"bc");
        assert!(line.ready());
        Ok(())
    }

    #[test]
    fn a_bad_reply_discards_the_rest_without_reading_past_the_limit() -> R<()> {
        let (mut line, mut peer) = connected(false)?;
        let files = [Print::of(b"a"), Print::of(b"bc")];
        line.ahead(&files);
        peer.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nab")?;
        let mut raw = vec![];
        let got = line.ask(Thing::File(files[0]), 1, &mut raw);
        assert!(matches!(got.err().as_deref().and_then(|e| e.downcast_ref()), Some(Fault::TooBig)));
        assert!(raw.is_empty() && line.asked.is_empty() && !line.ready());
        Ok(())
    }

    #[test]
    fn a_cut_keeps_only_the_bytes_of_the_current_file() -> R<()> {
        let (mut line, mut peer) = connected(false)?;
        let files = [Print::of(b"ab"), Print::of(b"c")];
        line.ahead(&files);
        peer.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\na")?;
        peer.shutdown(std::net::Shutdown::Write)?;
        let mut raw = vec![];
        assert!(line.ask(Thing::File(files[0]), 2, &mut raw).is_err());
        assert_eq!(raw, b"a");
        assert!(line.asked.is_empty() && !line.ready());
        Ok(())
    }

    #[test]
    fn one_question_that_fits_alone_is_not_a_batch() -> R<()> {
        let (mut line, _peer) = connected(false)?;
        line.to.host = "a".repeat(http::HEAD / 2);
        line.on = Some(silent());
        let files = [Print::of(b"a"), Print::of(b"b")];
        line.ahead(&files);
        let got = line.get(Thing::File(files[0]), 1);
        assert!(matches!(got.err().as_deref().and_then(|e| e.downcast_ref()), Some(Stop::Quiet)));
        Ok(())
    }

    #[test]
    fn plain_servers_get_one_request_at_a_time() -> R<()> {
        let (mut line, mut peer) = connected(true)?;
        line.ahead(&[Print::of(b"a"), Print::of(b"b")]);
        peer.set_nonblocking(true)?;
        assert!(matches!(peer.read(&mut [0]), Err(e) if e.kind() == io::ErrorKind::WouldBlock));
        Ok(())
    }
}
