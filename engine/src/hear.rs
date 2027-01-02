//! Reading what somebody sends us: a question, or something one of your devices is giving.
use crate::{R, ours, wire::Wire};
use ferry_core::{
    Fault,
    http::{self, Heard, Refusal},
};
use std::{io::Read, time::Duration};

/// Reads the top of one request, up to 8 KB. Nothing means they left.
pub(crate) fn listen(s: &mut (impl Wire + ?Sized), kept: &mut Vec<u8>) -> Result<Option<Vec<u8>>, Refusal> {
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
/// Asks something small, and hears all of the answer. Never more than `most` of it.
pub(crate) fn small(s: &mut (impl Wire + ?Sized), words: &[u8], most: u64) -> R<(Heard, Vec<u8>)> {
    s.write_all(words)?;
    let (mut kept, short) = (vec![], "They stopped in the middle of an answer");
    let head = listen(s, &mut kept).ok().flatten().ok_or(short)?;
    let heard = http::answer(&head, 0, most)?;
    if let Heard::Here(_, size) = heard {
        Read::take(&mut *s, size.saturating_sub(kept.len() as u64)).read_to_end(&mut kept)?;
        if kept.len() as u64 != size {
            return Err(short.into());
        }
    }
    Ok((heard, kept))
}
/// Reads what one of your devices is giving us. Some of it may have come with the question. The time starts again whenever
/// more of it comes, because it can be big.
pub(crate) fn given(s: &mut impl Wire, kept: &mut Vec<u8>, size: u64, patience: Duration) -> R<Vec<u8>> {
    all_of(s, kept, size, |s| s.give(patience))
}
/// Reads something small, all of it within this time.
pub(crate) fn short(s: &mut impl Wire, kept: &mut Vec<u8>, size: u64, time: Duration) -> R<Vec<u8>> {
    s.give(time);
    all_of(s, kept, size, |_| ())
}
fn all_of<S: Wire>(s: &mut S, kept: &mut Vec<u8>, size: u64, before: impl Fn(&mut S)) -> R<Vec<u8>> {
    if size > ours::MOST {
        return Err(Fault::TooBig.into());
    }
    let (size, mut b) = (size as usize, vec![0; 64 << 10]);
    let mut all: Vec<u8> = kept.drain(..size.min(kept.len())).collect();
    while all.len() < size {
        before(s);
        let n = s.read(b.get_mut(..(size - all.len()).min(64 << 10)).unwrap_or_default())?;
        if n == 0 {
            return Err(Fault::Damaged.into());
        }
        all.extend(b.iter().take(n));
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Read, Write};

    /// Sends one byte at a time, and counts how often its time started again.
    struct Slow(usize);
    impl Read for Slow {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            b.first_mut().map(|b| *b = b'x').ok_or(io::ErrorKind::InvalidInput)?;
            Ok(1)
        }
    }
    impl Write for Slow {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl Wire for Slow {
        fn give(&mut self, _: Duration) {
            self.0 += 1;
        }
        fn hush(&mut self, _: Duration) {}
        fn sent(&self) -> u64 {
            0
        }
    }

    #[test]
    fn something_small_gets_one_time_for_all_of_it() -> R<()> {
        let time = Duration::from_secs(10);
        for (small, times) in [(true, 1), (false, 20)] {
            let (mut s, mut kept) = (Slow(0), b"ab".to_vec());
            let all = if small { short(&mut s, &mut kept, 22, time)? } else { given(&mut s, &mut kept, 22, time)? };
            assert_eq!((all.len(), s.0), (22, times));
        }
        Ok(())
    }
}
