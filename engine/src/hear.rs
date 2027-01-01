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
/// Reads what one of your devices is giving us. Some of it may have come with the question.
pub(crate) fn given(s: &mut impl Wire, kept: &mut Vec<u8>, size: u64, patience: Duration) -> R<Vec<u8>> {
    if size > ours::MOST {
        return Err(Fault::TooBig.into());
    }
    let (size, mut b) = (size as usize, vec![0; 64 << 10]);
    let mut all: Vec<u8> = kept.drain(..size.min(kept.len())).collect();
    while all.len() < size {
        s.give(patience);
        let n = s.read(b.get_mut(..(size - all.len()).min(64 << 10)).unwrap_or_default())?;
        if n == 0 {
            return Err(Fault::Damaged.into());
        }
        all.extend(b.iter().take(n));
    }
    Ok(all)
}
