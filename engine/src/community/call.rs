//! Asking the Ferry that keeps a community. Each call has an end, however slowly they answer.
use crate::{
    R,
    copy::link as led,
    hear,
    invite::SCHEME,
    line::{Place, dial, quiet},
    tls,
    way::Way,
    wire::{Timed, Wire},
};
use ferry_core::{
    Print, PublicKey, SecretKey,
    http::{self, Caller, Heard, Thing},
};
use serde_json::Value;
use std::time::{Duration, Instant};

const QUIET: Duration = Duration::from_secs(10);
/// The list of everything said: 16,384 messages and 4,096 decisions, by their ids.
const LIST: u64 = 2 << 20;
/// The longest answer to something we give them.
const SAID: u64 = 16 << 10;
/// What stands before the secret. An older Ferry says that link is damaged, and never looks for a shelf behind it.
pub(super) const ASKS: &str = "/?member=";

/// Where a link leads, and what lets you in.
pub(super) fn link(text: &str) -> R<Place> {
    let wrong = "That isn't a link to a community. Copy the whole link they gave you";
    let (at, rest) = text.trim().strip_prefix(SCHEME).and_then(|link| link.split_once(ASKS)).ok_or(wrong)?;
    let (secret, key) = rest.split_once('#').ok_or(wrong)?;
    let secret = Print::read(secret).ok_or(wrong)?;
    place(at, key, Way::from_link(Caller::Member, secret))
}
pub(super) fn place(at: &str, key: &str, way: Way) -> R<Place> {
    let to =
        led(&format!("http://{at}/#{key}")).map_err(|_| "That link is damaged. Copy the whole link they gave you")?;
    Ok(Place { way: Some(way), ..to })
}
/// What they said about the community.
pub(super) struct About {
    pub(super) community: PublicKey,
    pub(super) name: String,
    pub(super) about: Option<String>,
    pub(super) all: Value,
}
pub(super) struct Call {
    s: Box<dyn Wire + Send>,
    line: Print,
    host: String,
    /// Whether they know who we are on this line.
    sat: bool,
    until: Instant,
}
impl Call {
    /// Rings them, proves we were invited, and hears who they are.
    pub(super) fn open(to: &Place, most: Duration) -> R<Call> {
        let until = Instant::now() + most;
        let away = |e: Box<dyn std::error::Error + Send + Sync>| {
            let why: String =
                if e.downcast_ref().is_some_and(quiet) { "it didn't answer".into() } else { e.to_string() };
            format!("Couldn't reach the Ferry that keeps this community: {why}")
        };
        let (s, line) = dial(&to.host).and_then(|s| tls::call(Timed::new(s, QUIET.min(most))?)).map_err(away)?;
        let mut call = Call { s: Box::new(s), line, host: to.host.clone(), sat: false, until };
        let proof = to.way.as_ref().ok_or("You need an invitation")?.prove(to.by, line)?;
        let raw = call.get(Thing::Line(Some(proof)), 32 << 10)?;
        let raw = raw.ok_or_else(|| format!("Couldn't get in: {}", Way::refused(to.way.as_ref())))?;
        tls::proved(&raw, line, to).map_err(away)?;
        Ok(call)
    }
    fn say(&mut self, words: &[u8], most: u64) -> R<Option<Vec<u8>>> {
        let left = self.until.saturating_duration_since(Instant::now());
        self.s.give(left.min(2 * QUIET));
        match hear::small(&mut *self.s, words, most)? {
            (Heard::Here(..), said) => Ok(Some(said)),
            (Heard::Missing, _) => Ok(None),
            (Heard::Full, _) => Err("The Ferry that keeps this community is busy. Try again in a moment".into()),
        }
    }
    pub(super) fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
        self.say(http::ask(thing, &self.host, 0).as_bytes(), most)
    }
    pub(super) fn give(&mut self, thing: Thing, what: &[u8]) -> R<Value> {
        let head = http::give(thing, &self.host, what.len() as u64);
        let said = self.say(&[head.as_bytes(), what].concat(), SAID)?;
        Ok(serde_json::from_slice(&said.ok_or("they turned it away")?)?)
    }
    /// What it's called, and everything said there once they know who we are.
    pub(super) fn about(&mut self) -> R<About> {
        let all = self.get(Thing::Talk(None), LIST)?.ok_or("This invitation doesn't work any more")?;
        let all: Value = serde_json::from_slice(&all)?;
        if all["ended"] == true && self.sat {
            // It ended while we were talking. They say why to whoever calls again.
            return Err("This has just ended".into());
        }
        if all["ended"] == true {
            return Err(No(ENDED, None).into());
        }
        if all["used"] == true {
            return Err(No(USED, None).into());
        }
        let wrong = "Whoever answered doesn't keep this community";
        let community = all["community"].as_str().and_then(PublicKey::read).ok_or(wrong)?;
        let keeps = Place { fallback: None, host: String::new(), by: community, lock: 0, plain: false, way: None };
        tls::proved(all["proof"].as_str().unwrap_or("").as_bytes(), self.line, &keeps).map_err(|_| wrong)?;
        let clean = |of: &str| all[of].as_str().and_then(super::called);
        Ok(About { community, name: clean("name").ok_or(wrong)?, about: clean("about"), all })
    }
    /// Shows which writer we are. The first to use an invitation is the only one it's for.
    pub(super) fn sit(&mut self, writer: &SecretKey) -> R<()> {
        let said = self.give(Thing::Talk(None), &tls::prove(self.line, writer)?)?;
        match () {
            _ if said["in"] == true => {
                self.sat = true;
                Ok(())
            }
            _ if said["removed"].is_object() || said["no"] == "removed" => Err(No(REMOVED, Some(said)).into()),
            _ if said["ended"] == true => Err(No(ENDED, None).into()),
            _ if said["in"] == false => Err(No(USED, None).into()),
            _ => Err("Whoever answered doesn't keep this community".into()),
        }
    }
}
const USED: &str = "Somebody has used this link already. Ask for one of your own";
const ENDED: &str = "This invitation has ended. Ask them for a new link";
const REMOVED: &str = "You were removed from this community, so this link doesn't let you in";

/// They told us themselves that we can't come in. Silence never means that. If we were removed, it's with all they said.
#[derive(Debug)]
pub(super) struct No(pub(super) &'static str, pub(super) Option<Value>);
impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for No {}
