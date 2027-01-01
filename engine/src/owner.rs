//! How you show it's you, on this computer. Coming from this computer proves nothing: another account, an app in a box or
//! anything that forwards calls from outside does too. So the way to your own page has a secret in it.
use crate::{R, answers::hex, disk, invite, share::Site, shelf::Shelf, sites, way::Way};
use aws_lc_rs::hmac::{HMAC_SHA256, Key, sign};
use ferry_core::{
    Print,
    http::{self, Caller, Refusal, Request},
};
use std::{
    fs,
    net::IpAddr,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// The usual port, until this folder has been shared through another.
pub(crate) const PORT: u16 = 7077;

/// The secret every path of yours starts with.
#[derive(Clone)]
pub(crate) struct Pass {
    pub(crate) secret: String,
    /// It's an app's own door, so there's nothing there for anybody else.
    pub(crate) app: bool,
    /// It's open to the network too, for as long as this says so. An app does that for your other devices.
    pub(crate) out: Option<Arc<AtomicBool>>,
}
impl Pass {
    /// Whether anybody may still come in. Only a door that was opened to the network is ever shut.
    pub(crate) fn lets_in(&self) -> bool {
        self.out.as_ref().is_none_or(|on| on.load(Ordering::Acquire))
    }
}

/// 32 letters nobody can guess.
pub(crate) fn fresh() -> R<String> {
    let mut secret = [0; 16];
    getrandom::fill(&mut secret).map_err(|_| "couldn't make a pass")?;
    Ok(hex(&secret))
}
/// The one for your own page. It's made once, so a bookmark keeps working, and only you can read the file.
pub(crate) fn page(home: &Path) -> R<String> {
    let at = home.join("page");
    let _turn = disk::turn(home, "page")?;
    let kept = fs::read_to_string(&at).ok();
    if let Some(kept) = kept.filter(|kept| kept.len() == 32 && kept.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Ok(kept);
    }
    let new = fresh()?;
    disk::secret(&at, new.as_bytes())?;
    Ok(new)
}
/// The one a website is given. It opens what guests see, and only for that website.
fn lent(secret: &str, site: &str) -> String {
    let key = Key::new(HMAC_SHA256, secret.as_bytes());
    hex(sign(&key, format!("ferry website 1 {site}").as_bytes()).as_ref().get(..16).unwrap_or_default())
}
/// By number, because `localhost` can also mean a second door on this computer that isn't ours, and somebody else could
/// be waiting there for the secret.
fn at(shelf: &Shelf, pass: &str) -> R<String> {
    Ok(format!("http://127.0.0.1:{}/{pass}/", shelf.own("port")?.unwrap_or(PORT.to_string())))
}
/// Where to read this shelf in a browser on this computer.
pub(crate) fn link(shelf: &Shelf, home: &Path) -> R<String> {
    at(shelf, &page(home)?)
}
/// What to say if this port is taken, in case it's by the same folder. It's how to see your link again.
pub(crate) fn already(shelf: &Shelf, home: &Path, port: u16) -> Option<String> {
    let last = shelf.own("port").ok()?? == port.to_string();
    last.then(|| link(shelf, home).ok())?.map(|at| format!(". If you're already sharing this folder, read it at {at}"))
}
/// Where a website you let in finds this shelf, from a browser on this computer.
pub(crate) fn link_for(shelf: &Shelf, home: &Path, site: &str) -> R<String> {
    at(shelf, &lent(&page(home)?, site))
}

/// Where somebody called from.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum From {
    /// This computer.
    Here,
    /// This home's network.
    Near,
    /// Another home, through a router or a helper. A helper may well be on this computer, and that proves nothing.
    Outside,
}
impl From {
    pub(crate) fn new(far: bool, who: IpAddr) -> From {
        match far {
            true => From::Outside,
            false if who.is_loopback() => From::Here,
            false => From::Near,
        }
    }
}

/// What they asked, and who they are. It's worked out again for every question, because whatever forwards calls may put
/// several people's on one line.
pub(crate) fn who(
    site: &Site,
    head: &[u8],
    from: From,
    line: Option<Print>,
    way: &mut Option<Way>,
) -> (Result<Request, Refusal>, Caller) {
    let near = from == From::Here;
    let through = |pass: &str| http::request(head, Some(pass), true).ok().filter(|asked| asked.thing.is_some());
    let Pass { secret, app, out } = &site.pass;
    if near && line.is_none() {
        // A browser says which website is asking, and other programs can say anything. So a website needs its own pass too.
        let website = || {
            let from = http::request(head, None, true).ok()?.site?;
            let let_in = site.with(sites::all).ok()?.contains(&from);
            let_in.then(|| through(&lent(secret, &from)))?
        };
        if let Some(asked) = through(secret).or_else(|| if *app { None } else { website() }) {
            return (Ok(asked), Caller::Owner);
        }
    }
    let heard = http::request(head, (*app && out.is_none()).then_some(secret.as_str()), near);
    let caller = invite::asking(site, line, heard.as_ref().ok(), way, from);
    (heard, caller)
}
