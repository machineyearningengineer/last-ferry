//! Pairing by a code you type, for a device that can't scan one. The digits say where to look on this network, so nothing has
//! to be announced or searched for. What they hold is checked without being sent: core/typed has the exchange.
//!
//! It stands beside the link that `devices::pair` made. Whichever is used first uses up both.
use crate::{
    R,
    answers::my_address,
    copy::link as led,
    devices, disk,
    invite::SCHEME,
    line::{Line, Place, dial},
    ours,
    owner::PORT,
    shelf::Shelf,
    tls,
    way::Way,
    wire::{Timed, Wire},
};
use aws_lc_rs::constant_time::verify_slices_are_equal;
use ferry_core::{
    Print, PublicKey,
    http::{self, Caller, Heard, Request, Thing},
};
use ferry_typed::{Agreed, Code, DOORS, SECRETS, Side};
use std::{io::Read, net::Ipv4Addr, time::Duration};

/// What the code is for, so it's no use anywhere else.
const ABOUT: &[u8] = b"ferry pair by code 1";
/// How often one code can be tried. Somebody guessing gets in once in about twenty thousand codes.
const TRIES: u32 = 5;
const NAME: &str = "typed";
const PATIENCE: Duration = Duration::from_secs(20);
const WRONG: &str = "That code didn't work. Check it, show a new one, or paste the link. A code lasts 10 minutes";

/// A code for the link that was just made, if one can lead to this door. `door` is where others reach it.
pub(crate) fn show(shelf: &Shelf, door: &str) -> R<Option<String>> {
    let secret = secret()?;
    let Some(code) = place(door).and_then(|(door, last)| Code::new(secret, door, last)) else {
        shelf.unset(NAME)?;
        return Ok(None);
    };
    shelf.set(NAME, &format!("{} {TRIES} {}", code.digits(), link(shelf)?))?;
    Ok(Some(code.shown()))
}
fn secret() -> R<u32> {
    // Far more than there are secrets, so each is as likely as the next.
    let any = getrandom::u64().map_err(|_| "couldn't make a code")?;
    Ok(u32::try_from(any % u64::from(SECRETS))?)
}
/// Which door it is, and the last number of its address.
fn place(door: &str) -> Option<(u8, u8)> {
    let at: std::net::SocketAddrV4 = door.strip_prefix("http://")?.split('/').next()?.parse().ok()?;
    // Only on a network at home or at work. A private network over the internet gives each device an address of its own kind.
    if !at.ip().is_private() {
        return None;
    }
    let door = u8::try_from(at.port().checked_sub(PORT)?).ok().filter(|door| *door < DOORS)?;
    Some((door, at.ip().octets()[3]))
}
/// The pairing link this code stands beside, as it's kept.
fn link(shelf: &Shelf) -> R<Print> {
    Ok(Print::of(shelf.own("pair")?.unwrap_or_default().as_bytes()))
}

/// Somebody who had something to say about the code, and hasn't proved it yet.
pub(crate) struct Meeting {
    agreed: Agreed,
    link: Print,
}
/// Takes one of the tries. Nothing, if no code is on the screen, or it has been tried too often.
fn tried(shelf: &Shelf, home: &std::path::Path) -> R<Option<(String, Print)>> {
    let kept = shelf.own(NAME)?.unwrap_or_default();
    let [code, left, whose] = kept.split(' ').collect::<Vec<_>>()[..] else { return Ok(None) };
    let (left, link) = (left.parse::<u32>().unwrap_or(0), link(shelf)?);
    if left == 0 || whose != link.to_string() || devices::waiting(shelf, home)?.is_none() {
        return Ok(None);
    }
    // Written down before we answer, and only if nobody else took this one.
    let less = format!("{code} {} {whose}", left - 1);
    Ok(shelf.swap(NAME, &kept, &less)?.then(|| (code.to_string(), link)))
}
/// What to say to somebody with a code. Anybody on the network may ask, so nothing means they hear what every stranger hears.
pub(crate) fn answer(
    shelf: &Shelf,
    home: &std::path::Path,
    me: PublicKey,
    line: Print,
    asked: &Request,
    meeting: &mut Option<Meeting>,
) -> R<Option<Vec<u8>>> {
    if asked.only_head || asked.gives.is_some() || asked.from > 0 {
        return Ok(None);
    }
    disk::sharing(home)?;
    match asked.thing {
        Some(Thing::Meet(theirs)) => {
            *meeting = None;
            let Some((code, link)) = tried(shelf, home)? else { return Ok(None) };
            let (side, name) = (Side::new(code.as_bytes(), ABOUT, line.as_bytes(), &random()?), me.to_string());
            let Some(agreed) = side.hear(theirs, false, (b"", name.as_bytes())) else { return Ok(None) };
            *meeting = Some(Meeting { agreed, link });
            Ok(Some([side.says().as_bytes(), name.as_bytes()].concat()))
        }
        Some(Thing::Met(proof)) => {
            let Some(Meeting { agreed, link: whose }) = meeting.take() else { return Ok(None) };
            let right = verify_slices_are_equal(agreed.proof(true).as_bytes(), proof.as_bytes()).is_ok();
            let kept = shelf.own("pair")?.unwrap_or_default();
            // Another code may have been shown since, and whoever deletes the link first gets in.
            let fits = right && whose == link(shelf)? && devices::waiting(shelf, home)?.is_some();
            if !fits || !shelf.used(&kept)? {
                return Ok(None);
            }
            shelf.unset(NAME)?;
            Ok(Some([&agreed.proof(false).as_bytes()[..], &ours::secret(home, false)?].concat()))
        }
        _ => Ok(None),
    }
}
fn random() -> R<[u8; 64]> {
    let mut new = [0; 64];
    getrandom::fill(&mut new).map_err(|_| "couldn't make a key")?;
    Ok(new)
}

/// Where a code leads from here: the same network, and the number it says.
pub(crate) fn near(code: &Code) -> R<String> {
    let me: Option<Ipv4Addr> = my_address().and_then(|me| me.parse().ok());
    let [a, b, c, _] = me.ok_or("Connect to the same Wi-Fi as your other device first")?.octets();
    Ok(format!("{}:{}", Ipv4Addr::new(a, b, c, code.last), PORT + u16::from(code.door)))
}
/// Whose device it is, and what your devices share, from whoever is at `host`, if they have this code too. `go` says whether
/// to carry on once we've heard whose it is. That isn't proved by then, so it's only good for asking you something.
pub(crate) fn meet(host: &str, code: &Code, go: impl FnOnce(PublicKey) -> R<bool>) -> R<Option<(PublicKey, Vec<u8>)>> {
    let missing = |_| "Couldn't find your other device. Keep its code on the screen and use the same Wi-Fi on both, or paste its link here";
    let (mut s, line) = tls::call(Timed::new(dial(host).map_err(missing)?, PATIENCE)?)?;
    let side = Side::new(code.digits().as_bytes(), ABOUT, line.as_bytes(), &random()?);
    let heard = ask(&mut s, Thing::Meet(side.says()), host)?.ok_or(WRONG)?;
    let (theirs, name) = heard.split_first_chunk::<32>().ok_or(WRONG)?;
    let by = std::str::from_utf8(name).ok().and_then(PublicKey::read).ok_or(WRONG)?;
    let agreed = side.hear(Print::from_bytes(*theirs), true, (b"", name)).ok_or(WRONG)?;
    if !go(by)? {
        return Ok(None);
    }
    let heard = ask(&mut s, Thing::Met(agreed.proof(true)), host)?.ok_or(WRONG)?;
    let (proof, secret) = heard.split_first_chunk::<32>().ok_or(WRONG)?;
    verify_slices_are_equal(agreed.proof(false).as_bytes(), proof).map_err(|_| WRONG)?;
    Ok(Some((by, secret.to_vec())))
}
/// One small question. Nothing, if they said no.
fn ask(s: &mut impl Wire, thing: Thing, host: &str) -> R<Option<Vec<u8>>> {
    const MOST: u64 = 256;
    s.give(PATIENCE);
    s.write_all(http::ask(thing, host, 0).as_bytes())?;
    let (mut all, mut b) = (vec![], [0; 1024]);
    let end = loop {
        if let Some(end) = http::end(&all, 0) {
            break end;
        }
        let n = s.read(&mut b)?;
        if n == 0 || all.len() > http::HEAD {
            return Ok(None);
        }
        all.extend(b.iter().take(n));
    };
    let mut said = all.split_off(end);
    match http::answer(&all, 0, MOST).map_err(|_| WRONG)? {
        Heard::Here(_, size) => {
            let left = size.saturating_sub(said.len() as u64);
            s.take(left).read_to_end(&mut said)?;
            Ok((said.len() as u64 == size).then_some(said))
        }
        Heard::Full => Err("Your other device is busy. Try again in a moment".into()),
        Heard::Missing => Ok(None),
    }
}

/// Who a link or a code leads to, where that is, and what your devices share. Nothing, if `go` says to stop: it hears who it
/// is before the link or the code is used up, because those only work once.
pub(crate) type Found = (PublicKey, String, Vec<u8>);
pub(crate) fn found(said: &str, go: impl FnOnce(PublicKey) -> R<bool>) -> R<Option<Found>> {
    if let Some(code) = Code::read(said) {
        let host = near(&code)?;
        let met = meet(&host, &code, go)?;
        return Ok(met.map(|(by, secret)| (by, format!("http://{host}/#{by}"), secret)));
    }
    let wrong = "That isn't a pairing code or link. Type the 8 digits on your other device";
    let (at, rest) = said.strip_prefix(SCHEME).and_then(|link| link.split_once("/?pair=")).ok_or(wrong)?;
    let (once, key) = rest.split_once('#').ok_or(wrong)?;
    let (once, door) = (Print::read(once).ok_or(wrong)?, format!("http://{at}/#{key}"));
    let to: Place = led(&door).map_err(|_| wrong)?;
    if !go(to.by)? {
        return Ok(None);
    }
    let (by, to) = (to.by, Place { way: Some(Way::from_link(Caller::Pairing, once)), ..to });
    let secret = Line::new(to).get(Thing::Pair(once), 32);
    let secret =
        secret.map_err(|e| format!("Couldn't pair: {e}. A link works once, and for {} minutes", devices::MINUTES))?;
    Ok(Some((by, door, secret)))
}

#[cfg(test)]
mod tests;
