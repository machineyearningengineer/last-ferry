//! Getting one page: from this disk if it's here in any chapter, or from people who have it. Whoever it came from, it
//! only counts if its fingerprint is right.
use crate::{
    R,
    action::Asked,
    disk::Bytes,
    line::{Fill, Line, Place},
    shelf::Shelf,
};
use ferry_core::{Fault, Picture, Print, PublicKey, archive::Entry, format::File as Page, http::Thing};
use serde_json::Map;
use std::{fmt, fs::File, path::Path, thread::sleep, time::Duration};

/// Already on this disk, in any chapter? Then don't fetch it, but do check it.
pub(crate) fn local(shelf: &Shelf, print: &Print) -> Option<Vec<u8>> {
    shelf.places(print).ok()?.into_iter().find_map(|x| {
        let (f, found) = (File::open(&x.path).ok()?, x.found);
        let (start, packed, squeezed) = (found.start, found.packed, found.squeezed);
        let entry = Entry { name: found.name, start, packed, size: found.bytes, squeezed, crc: 0 };
        entry.bytes(&Bytes(&f, f.metadata().ok()?.len())).ok().filter(|b| Print::of(b) == *print)
    })
}

/// One page as a picture, for somebody who can look at it: what kind it is, its bytes, and which page of how many.
pub fn picture(home: &Path, folder: &Path, release: &str, page: u64) -> R<(&'static str, Vec<u8>, String)> {
    let shelf = Asked { folder, home, told: &Map::new(), say: &|_| {} }.shelf()?;
    let release = Print::read(release).ok_or("`release` isn't from the list of works")?;
    let work = shelf.work_of(&release)?.ok_or("There's no such work on this shelf")?;
    let all = shelf.pages_of(work.id)?;
    let found = usize::try_from(page).ok().and_then(|n| all.get(n.checked_sub(1)?)).ok_or("There's no such page")?;
    let kind = found.kind.picture().ok_or("This version can't open that page yet. It isn't a picture")?;
    let bytes = local(&shelf, &found.print).ok_or("That page isn't on this device yet, or it's damaged")?;
    Ok((kind.mime(), bytes, format!("{}, page {page} of {}", shelf.titled(&work), all.len())))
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
/// People who might have one page, in the order to ask them.
pub(crate) struct People(Vec<Person>);
struct Person {
    by: PublicKey,
    line: Line,
    /// They may be asked for what's being mended now.
    asked: bool,
}
impl People {
    /// `idle` means nobody is waiting for it.
    pub(crate) fn new(places: impl IntoIterator<Item = Place>, idle: bool) -> People {
        let person = |at: Place| {
            let (by, mut line) = (at.by, Line::new(at));
            line.idle = idle;
            Person { by, line, asked: false }
        };
        People(places.into_iter().map(person).collect())
    }
    /// Says who may be asked from here on. Until then, nobody is.
    pub(crate) fn only(&mut self, may: impl Fn(PublicKey) -> bool) {
        self.0.iter_mut().for_each(|person| person.asked = may(person.by));
    }
    /// The first right answer. If one of them stops halfway, the next carries on from the same byte. The first person's
    /// reason is the one worth hearing, because they're who you chose.
    pub(crate) fn any(&mut self, p: &Page) -> R<Vec<u8>> {
        let (mut to, mut why, mut round) = (vec![], None, 0);
        loop {
            let before = to.len();
            for person in self.0.iter_mut().filter(|person| person.might()) {
                match one(&mut person.line, p, &mut to) {
                    Err(e) if !e.is::<Lie>() => drop(why.get_or_insert(e)),
                    done => return done,
                }
            }
            // Only worth waiting for somebody who started. A page nobody has won't turn up.
            round = if to.len() > before { 0 } else { round + 1 };
            if to.is_empty() || round >= ROUNDS || !self.0.iter().any(Person::might) {
                return Err(why.unwrap_or_else(|| "nobody who might have it can be reached".into()));
            }
            sleep(Duration::from_millis(250 << round));
        }
    }
}
impl Person {
    fn might(&self) -> bool {
        self.asked && self.line.answers()
    }
}
/// The page from one person, from wherever it had got to.
pub(crate) fn one(line: &mut Line, p: &Page, to: &mut dyn Piece) -> R<Vec<u8>> {
    let began = to.size();
    // The last byte may have arrived just before somebody pulled the plug.
    if began < p.bytes {
        line.carry_on(Thing::File(p.print), p.bytes, to)?;
    }
    let b = to.bytes()?;
    if Print::of(&b) != p.print {
        // Part of it came from somebody else, so nobody can say whose half was wrong. Start clean with this one.
        to.empty()?;
        return if began > 0 { one(line, p, to) } else { Err(Fault::Changed.into()) };
    }
    // A kind we don't know can't be looked at, so there's nothing to catch anybody out on.
    if p.kind.picture().is_some_and(|said| Picture::of(&b) != Some(said)) {
        to.empty()?;
        return Err(Lie.into());
    }
    Ok(b)
}
