//! A connection that keeps time.
//!
//! Somebody can send one byte now and then for ever. A private line hides that until a whole message is here, so the clock
//! has to be underneath it.
use rustls::StreamOwned;
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    net::TcpStream,
    time::{Duration, Instant},
};

/// How much goes before we say so. It's small enough to see how quickly somebody slow is taking it.
const PIECE: usize = 32 << 10;

/// How bytes come and go, private or not.
pub(crate) trait Wire: Read + Write {
    /// How long everything they send from now on may take, until this is said again.
    fn give(&mut self, time: Duration);
    /// How long they may say nothing before a read gives up. It can be tried again.
    fn hush(&mut self, most: Duration);
    /// Every byte that has left so far.
    fn sent(&self) -> u64;
    /// Sends these, and says after each piece how much has gone.
    fn hand(&mut self, b: &[u8], gone: &mut dyn FnMut(u64)) -> io::Result<()> {
        for some in b.chunks(PIECE) {
            self.write_all(some)?;
            gone(some.len() as u64);
        }
        Ok(())
    }
    /// Sends part of a file, the same way.
    fn pour(&mut self, f: &mut File, start: u64, n: u64, gone: &mut dyn FnMut(u64)) -> io::Result<()> {
        f.seek(SeekFrom::Start(start))?;
        let mut f = f.take(n);
        let (mut b, mut sent) = (vec![0; (256 << 10).min(n as usize + 1)], 0);
        loop {
            let k = f.read(&mut b)?;
            if k == 0 {
                break;
            }
            self.hand(&b[..k], gone)?;
            sent += k as u64;
        }
        if sent == n { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
    }
}

pub(crate) struct Timed {
    s: TcpStream,
    /// How long they may send nothing at all.
    quiet: Duration,
    until: Instant,
    sent: u64,
}
impl Timed {
    pub(crate) fn new(s: TcpStream, quiet: Duration) -> io::Result<Timed> {
        s.set_write_timeout(Some(quiet * 2))?;
        s.set_nodelay(true)?;
        Ok(Timed { s, quiet, until: Instant::now() + quiet, sent: 0 })
    }
    fn wait(&self) -> io::Result<()> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match self.s.set_read_timeout(Some(left.min(self.quiet))) {
            // A Mac says “invalid argument” on a line the other end has closed. Reading never waits on one, and what they
            // said last is still there.
            Err(e) if e.kind() == io::ErrorKind::InvalidInput => Ok(()),
            set => set,
        }
    }
    /// The connection, for somebody who keeps time another way.
    pub(crate) fn back(self) -> TcpStream {
        self.s
    }
    /// The first byte they sent, still there to be read.
    pub(crate) fn first(&self) -> io::Result<Option<u8>> {
        self.wait()?;
        let mut b = [0];
        Ok((self.s.peek(&mut b)? > 0).then_some(b[0]))
    }
}
impl Read for Timed {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.wait()?;
        self.s.read(b)
    }
}
impl Write for Timed {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.s.write(b)?;
        self.sent += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.s.flush()
    }
}
impl Wire for Timed {
    fn give(&mut self, time: Duration) {
        self.until = Instant::now() + time;
    }
    fn hush(&mut self, most: Duration) {
        self.quiet = most;
    }
    fn sent(&self) -> u64 {
        self.sent
    }
    /// On Linux this never brings the page into our program: the disk hands it to the network.
    #[cfg(target_os = "linux")]
    fn pour(&mut self, f: &mut File, start: u64, n: u64, gone: &mut dyn FnMut(u64)) -> io::Result<()> {
        f.seek(SeekFrom::Start(start))?;
        let (mut at, end) = (start, start + n);
        while at < end {
            let done = io::copy(&mut (&mut *f).take((end - at).min(PIECE as u64)), &mut self.s);
            // Wherever the file was read up to has been sent, even if they left halfway.
            let some = f.stream_position()?.saturating_sub(at);
            self.sent += some;
            if done? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            at += some;
            gone(some);
        }
        Ok(())
    }
}
impl<C> Wire for StreamOwned<C, Timed>
where
    StreamOwned<C, Timed>: Read + Write,
{
    fn give(&mut self, time: Duration) {
        self.sock.give(time);
    }
    fn hush(&mut self, most: Duration) {
        self.sock.hush(most);
    }
    fn sent(&self) -> u64 {
        self.sock.sent()
    }
}
