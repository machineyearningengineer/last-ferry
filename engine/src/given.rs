//! What a ferry hands over for each thing somebody can ask for.
use crate::{
    R, answers, coming,
    disk::Bytes,
    dress, reading, room, scan,
    share::{JSON, Site},
    shelf::{Found, Shelf, Stamp, named},
    wire::Wire,
};
use ferry_core::{Picture, Print, archive::Entry, http::Thing};
use std::{fs::File, io};

fn one_work(shelf: &Shelf, print: &Print) -> R<Option<serde_json::Value>> {
    shelf.work_of(print)?.map(|w| reading::chapter(shelf, &w)).transpose()
}
pub(crate) enum Body {
    Bytes(Vec<u8>),
    Part(File, u64, u64),
}
impl Body {
    pub(crate) fn size(&self) -> u64 {
        match self {
            Body::Bytes(b) => b.len() as u64,
            Body::Part(_, _, n) => *n,
        }
    }
    /// `gone` hears after each piece how much that was, and nothing more goes until it's done.
    pub(crate) fn send(self, from: u64, to: &mut impl Wire, gone: &mut dyn FnMut(u64)) -> io::Result<()> {
        match self {
            Body::Bytes(b) => to.hand(b.get(from as usize..).unwrap_or(&[]), gone),
            Body::Part(mut f, start, n) => to.pour(&mut f, start + from, n - from, gone),
        }
    }
}
/// What a browser is told it's getting. It only hears about pictures. A publisher can call anything else what they like, and
/// a page they wrote mustn't run as if it were ours.
fn kind(picture: Option<Picture>) -> &'static str {
    picture.map_or("application/octet-stream", Picture::mime)
}
/// `all` is for you and your own devices. Anybody else only gets what isn't private, and can't tell that there's more.
pub(crate) fn answer(site: &Site, thing: Thing, after: &str, all: bool) -> R<Option<(Body, &'static str)>> {
    let text = |s: &str, kind| Ok(Some((Body::Bytes(s.as_bytes().to_vec()), kind)));
    if let Thing::File(print) | Thing::Have(print) = thing
        && !all
        && !site.with(|s| s.shows(&print))?
    {
        return Ok(None);
    }
    match thing {
        Thing::Home => text(&dress::page(&site.home), "text/html; charset=utf-8"),
        Thing::Part("/words.woff2") => {
            Ok(Some((Body::Bytes(include_bytes!("../../site/words.woff2").to_vec()), "font/woff2")))
        }
        Thing::Part(path) => {
            let script = match path {
                "/shelf.js" => include_str!("web/shelf.js"),
                "/ferry.js" => include_str!("../../prototype/ferry.js"),
                "/keys.js" => include_str!("../../prototype/keys.js"),
                "/mldsa.js" => include_str!("../../prototype/mldsa.js"),
                _ => return Ok(None),
            };
            text(script, "text/javascript")
        }
        // Only on a private line, and `talk` answers them there.
        Thing::Line(_) | Thing::Pair(_) => Ok(None),
        Thing::Who => text(&site.key.public().to_string(), "text/plain"),
        Thing::Newest(key) if key == site.key.public() => {
            // Between hiding something and signing the shelf again there's none. They ask again.
            let theirs = |s: &Shelf| s.own(&named(false, "newest"));
            let mine = |s: &Shelf| if all { s.own(&named(true, "newest")) } else { Ok(None) };
            match site.with(|s| Ok(mine(s)?.or(theirs(s)?)))? {
                Some(newest) => text(&newest, JSON),
                None => Ok(None),
            }
        }
        // Other people's notices are theirs to give out. We only have their lists.
        Thing::Newest(_) => Ok(None),
        Thing::State => text(&site.with(answers::how)?.0.to_string(), JSON),
        Thing::Works => text(&site.with(|s| answers::screen(s, after, 60))?.to_string(), JSON),
        Thing::Places => text(&site.with(reading::places)?.to_string(), JSON),
        Thing::Work(print) => match site.with(|s| one_work(s, &print))? {
            Some(chapter) => text(&chapter.to_string(), JSON),
            None => Ok(None),
        },
        // Half a chapter is worth sharing too. Whoever asks can see which pages are here, and checks each one.
        // One that's leaving this device doesn't count as here, and neither does one that can't be read now. Your other
        // devices let go of theirs when this one has it.
        Thing::Have(print) => Ok(site
            .with(|s| {
                let here =
                    |_: &_| matches!(room::leaving(s, &site.home, &print), Ok(false)) && scan::plugged(s).is_ok();
                let listed = listed(s, &print)?.filter(here);
                let Some((_, pages)) = listed else { return Ok(None) };
                let have = coming::sure(s, &pages)?;
                // Only a finished chapter counts as all of it. The pages of one that's asleep or still arriving can be
                // thrown away, and your other devices let go of theirs when this one has it. This is asked last, because
                // the chapter may have left in the meantime.
                let all_of_it = have.count() == pages.len();
                Ok((!all_of_it || room::counts(s, &site.home, &print, all)?).then_some(have))
            })?
            .map(|have| (Body::Bytes(have.bits().to_vec()), "application/octet-stream"))),
        Thing::File(print) => {
            for p in site.with(|s| s.places(&print))? {
                // If the file changed since we read it, those bytes may be something else now. Try the next place.
                let Ok(f) = File::open(&p.path) else { continue };
                let now = Stamp::of(&f.metadata()?);
                if now.size != p.stamp.size || (p.stamp.changed != -1 && now != p.stamp) {
                    continue;
                }
                let x = p.found;
                if !x.squeezed {
                    return Ok(Some((Body::Part(f, x.start, x.packed), kind(x.kind.picture()))));
                }
                let entry =
                    Entry { name: x.name, start: x.start, packed: x.packed, size: x.bytes, squeezed: true, crc: 0 };
                if let Ok(b) = entry.bytes(&Bytes(&f, now.size as u64)) {
                    return Ok(Some((Body::Bytes(b), kind(x.kind.picture()))));
                }
            }
            if let Some((f, size, picture)) = coming::page(&site.with(|s| Ok(s.root.clone()))?, &print) {
                return Ok(Some((Body::Part(f, 0, size), kind(picture))));
            }
            if let Some(mine) =
                site.with(|s| Ok(if all { s.mine(&print, true)? } else { None }.or(s.mine(&print, false)?)))?
            {
                return text(&mine, JSON);
            }
            Ok(site.with(|s| listed(s, &print))?.map(|(raw, _)| (Body::Bytes(raw), JSON)))
        }
    }
}
/// A signed list and the pages on it, whether the chapter is finished or still arriving.
fn listed(shelf: &Shelf, print: &Print) -> R<Option<(Vec<u8>, Vec<Found>)>> {
    let (Some(raw), Some(work)) = (shelf.release(print)?, shelf.work_of(print)?) else { return Ok(None) };
    Ok(Some((raw, shelf.pages_of(work.id)?)))
}

/// A scoped line has no path to the full shelf, its parts or the owner's routes.
pub(crate) fn limited(site: &Site, thing: Thing, scope: Print) -> R<Option<(Body, &'static str)>> {
    let offered =
        |what: &str| site.with(|s| s.offered(scope, what)).map(|v| v.map(|raw| (Body::Bytes(raw.into_bytes()), JSON)));
    match thing {
        Thing::Newest(key) if key == site.key.public() => offered("newest"),
        Thing::File(print) | Thing::Have(print) => {
            if site.with(|s| s.selected(scope, print))? {
                answer(site, thing, "", false)
            } else if matches!(thing, Thing::File(_)) {
                offered(&print.to_string())
            } else {
                Ok(None)
            }
        }
        Thing::Who => answer(site, thing, "", false),
        _ => Ok(None),
    }
}
