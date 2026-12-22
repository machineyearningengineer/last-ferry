//! One open line to another ferry, kept open between pages.
use crate::R;
use ferry_core::http::{self, Thing};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) struct Line {
    host: String,
    on: Option<BufReader<TcpStream>>,
}
impl Line {
    pub(crate) fn new(host: &str) -> Line {
        Line { host: host.into(), on: None }
    }
    /// Asks for something, and never takes more than `most` bytes. A line that dropped is opened again, once.
    pub(crate) fn get(&mut self, thing: Thing, most: u64) -> R<Vec<u8>> {
        let kept = self.on.is_some();
        match self.ask(thing, most) {
            Err(_) if kept => self.ask(thing, most),
            got => got,
        }
    }
    fn ask(&mut self, thing: Thing, most: u64) -> R<Vec<u8>> {
        // Only a line that finished cleanly is put back.
        let mut s = match self.on.take() {
            Some(s) => s,
            None => self.open()?,
        };
        s.get_mut().write_all(http::ask(thing, &self.host).as_bytes())?;
        let mut head = vec![];
        while http::end(&head, head.len().saturating_sub(4)).is_none() {
            let left = (http::HEAD + 1).saturating_sub(head.len());
            if s.by_ref().take(left as u64).read_until(b'\n', &mut head)? == 0 {
                return Err("it hung up".into());
            }
        }
        let long = http::answer(&head, most)?.ok_or("it doesn't have that")?;
        let mut b = vec![];
        s.by_ref().take(long).read_to_end(&mut b)?;
        if b.len() as u64 != long {
            return Err("it hung up".into());
        }
        self.on = Some(s);
        Ok(b)
    }
    fn open(&self) -> R<BufReader<TcpStream>> {
        let s = TcpStream::connect(&self.host)?;
        s.set_read_timeout(Some(PATIENCE))?;
        s.set_write_timeout(Some(PATIENCE))?;
        s.set_nodelay(true)?;
        Ok(BufReader::new(s))
    }
}
