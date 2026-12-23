//! Getting one page: from this disk if it's here in any chapter, or from people who have it. Whoever it came from, it
//! only counts if its fingerprint is right.
use crate::{
    R,
    disk::Bytes,
    line::{Fill, Held, Line},
    shelf::Shelf,
};
use ferry_core::{Fault, Picture, Print, archive::Entry, format::Page, http::Thing};
use std::{fmt, fs::File, thread::sleep, time::Duration};

/// Already on this disk, in any chapter? Then don't fetch it, but do check it.
pub(crate) fn local(shelf: &Shelf, print: &Print) -> Option<Vec<u8>> {
    shelf.places(print).ok()?.into_iter().find_map(|x| {
        let (f, found) = (File::open(&x.path).ok()?, x.found);
        let (start, packed, squeezed) = (found.start, found.packed, found.squeezed);
        let entry = Entry { name: found.name, start, packed, size: found.bytes, squeezed, crc: 0 };
        entry.bytes(&Bytes(&f, f.metadata().ok()?.len())).ok().filter(|b| Print::of(b) == *print)
    })
}

/// The publisher signed something as a picture, and it isn't one. Asking anybody else won't help.
#[derive(Debug)]
pub(crate) struct Lie;
impl fmt::Display for Lie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("it says it's a picture and it isn't")
    }
}
impl std::error::Error for Lie {}

/// A page on its way. What's here is kept, so the next person only has to send the rest.
pub(crate) trait Piece: Fill {
    /// Everything so far.
    fn bytes(&self) -> R<Vec<u8>>;
}
impl Piece for Vec<u8> {
    fn bytes(&self) -> R<Vec<u8>> {
        Ok(self.clone())
    }
}

/// How often to go round everybody again when nothing new arrives. Each wait is longer than the last.
const ROUNDS: u32 = 3;
/// People who might have it, in the order to ask them. False is somebody who can't be reached.
pub(crate) struct People(Vec<(Line, bool)>);
impl People {
    pub(crate) fn new<'a>(hosts: impl IntoIterator<Item = &'a str>) -> People {
        People(hosts.into_iter().map(|h| (Line::new(h), true)).collect())
    }
    /// Somebody else who might have it, unless they're here already.
    pub(crate) fn join(&mut self, host: &str) {
        if !self.0.iter().any(|(line, _)| line.host() == host) {
            self.0.push((Line::new(host), true));
        }
    }
    /// The page, and whether `who` sent it. They're asked first, then anybody.
    pub(crate) fn fetch(&mut self, who: &str, p: &Page, to: &mut dyn Piece) -> R<(Vec<u8>, bool)> {
        if let Some(n) = self.0.iter().position(|(line, _)| line.host() == who) {
            // They've answered since, or they wouldn't have been chosen.
            let (line, _) = self.0.remove(n);
            self.0.insert(0, (line, true));
        }
        let b = self.any(p, to)?;
        Ok((b.0, b.1 == who))
    }
    /// The first right answer, and who gave it. If one of them stops halfway, the next carries on from the same byte. Somebody who can't
    /// be reached isn't asked again. The first person's reason is the one worth hearing, because they're who you chose.
    pub(crate) fn any(&mut self, p: &Page, to: &mut dyn Piece) -> R<(Vec<u8>, String)> {
        let (mut why, mut round) = (None, 0);
        loop {
            let before = to.size();
            for (line, there) in self.0.iter_mut().filter(|(_, there)| *there) {
                match one(line, p, to) {
                    Ok(b) => return Ok((b, line.host().into())),
                    Err(e) if e.is::<Lie>() || e.is::<Held>() => return Err(e),
                    Err(e) => {
                        *there = line.answers();
                        why.get_or_insert(e);
                    }
                }
            }
            // Only worth waiting for somebody who started. A page nobody has won't turn up.
            round = if to.size() > before { 0 } else { round + 1 };
            if to.size() == 0 || round >= ROUNDS || !self.0.iter().any(|(_, there)| *there) {
                return Err(why.unwrap_or_else(|| "nobody who might have it can be reached".into()));
            }
            sleep(Duration::from_millis(250 << round));
        }
    }
}
fn one(line: &mut Line, p: &Page, to: &mut dyn Piece) -> R<Vec<u8>> {
    let began = to.size();
    // The last byte may have arrived just before somebody pulled the plug.
    if began < p.bytes {
        line.carry_on(Thing::Page(p.print), p.bytes, to)?;
    }
    let b = to.bytes()?;
    if Print::of(&b) != p.print {
        // Part of it came from somebody else, so nobody can say whose half was wrong. Start clean with this one.
        to.empty()?;
        return if began > 0 { one(line, p, to) } else { Err(Fault::Changed.into()) };
    }
    if Picture::of(&b) != Some(p.picture) {
        to.empty()?;
        return Err(Lie.into());
    }
    Ok(b)
}
