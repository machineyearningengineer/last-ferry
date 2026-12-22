//! Getting one page: from this disk if it's here in any chapter, or from people who have it. Whoever it came from, it
//! only counts if its fingerprint is right.
use crate::{R, disk::Bytes, line::Line, shelf::Shelf};
use ferry_core::{Picture, Print, archive::Entry, format::Page, http::Thing};
use std::fs::File;

/// Already on this disk, in any chapter? Then don't fetch it, but do check it.
pub(crate) fn local(shelf: &Shelf, print: &Print) -> Option<Vec<u8>> {
    shelf.places(print).ok()?.into_iter().find_map(|x| {
        let (f, found) = (File::open(&x.path).ok()?, x.found);
        let (start, packed, squeezed) = (found.start, found.packed, found.squeezed);
        let entry = Entry { name: found.name, start, packed, size: found.bytes, squeezed, crc: 0 };
        entry.bytes(&Bytes(&f, f.metadata().ok()?.len())).ok().filter(|b| Print::of(b) == *print)
    })
}

/// People who might have it, in the order to ask them.
pub(crate) struct People(Vec<(Line, bool)>);
impl People {
    pub(crate) fn new<'a>(hosts: impl IntoIterator<Item = &'a str>) -> People {
        People(hosts.into_iter().map(|h| (Line::new(h), true)).collect())
    }
    /// The first right answer. Somebody who can't be reached isn't asked again. The first person's reason is the one
    /// worth hearing, because they're who you chose.
    pub(crate) fn fetch(&mut self, p: &Page) -> R<Vec<u8>> {
        let mut why = None;
        for (line, there) in self.0.iter_mut().filter(|(_, there)| *there) {
            match one(line, p) {
                Ok(b) => return Ok(b),
                Err(e) => {
                    *there = line.answers();
                    why.get_or_insert(e);
                }
            }
        }
        Err(why.unwrap_or_else(|| "nobody who might have it can be reached".into()))
    }
}
fn one(line: &mut Line, p: &Page) -> R<Vec<u8>> {
    let b = line.get(Thing::Page(p.print), p.bytes)?;
    if Print::of(&b) != p.print {
        return Err("a page was changed on the way".into());
    }
    if Picture::of(&b) != Some(p.picture) {
        return Err("it says it's a picture and it isn't".into());
    }
    Ok(b)
}
