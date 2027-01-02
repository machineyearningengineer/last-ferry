//! The few words of HTTP that ferries speak: read one thing, or part of it.
use crate::{Fault, Print, PublicKey, Sure};
use alloc::{format, string::String, vec::Vec};
use core::net::IpAddr;

/// The most bytes a request or the top of a reply may take.
pub const HEAD: usize = 8 << 10;

/// What our own page is made of: the shelf, the web client that checks every page itself, its signatures, and its lettering.
pub const PARTS: [&str; 5] = ["/shelf.js", "/ferry.js", "/keys.js", "/mldsa.js", "/words.woff2"];

/// Tells a browser to keep this from every website that isn't let in.
const ALOOF: &str = "cross-origin-resource-policy: same-origin\r\nvary: origin\r\n";

cases! {
    /// Everything a ferry can be asked for. Adding one here makes the compiler ask every program for an answer.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Thing {
        Home => "The page for reading in a browser.",
        Part(&'static str) => "A part of that page. One of [`PARTS`].",
        Who => "This ferry's key.",
        Line(Option<Print>) => "Proof that this ferry is on the other end of a private line. Whoever has to be known first sends their own with it.",
        Newest(PublicKey) => "The newest thing this key has signed. The only file that ever changes.",
        State => "What's kept and what's wrong, for the owner.",
        Works => "One screen of the shelf, for an app on this computer to draw.",
        Places => "Where you are in everything, for our own page. It gives back where you are now.",
        Work(Print) => "One work's title and pages, for an app on this computer to draw.",
        File(Print) => "Whatever has this fingerprint: a shelf, a release or a page.",
        Have(Print) => "Which pages of a release are here.",
        Verified(Print) => "A fresh read of every page before another device lets go.",
        Pair(Print) => "The way in for one more device of yours. It works once.",
        Meet(Print) => "The first word from somebody typing a code that's on the screen here. Nobody may have it by these rules.",
        Met(Print) => "Their proof that they had the code. The same goes for this.",
        Talk(Option<Print>) => "What's said in the community a member was invited to, or one message of it. They give theirs the same way.",
    }
}
impl Thing {
    /// From the path in a request. Anything that isn't exactly one of ours is nothing.
    pub fn read(path: &str) -> Option<Thing> {
        use Thing::*;
        let plain = [Home, Who, Line(None), State, Works, Places, Talk(None)].into_iter().chain(PARTS.map(Part));
        let print = path.rsplit_once('/').and_then(|(_, name)| Print::read(name));
        let named = [File, Verified, Have, Work, Pair, Meet, Met, |p| Line(Some(p)), |p| Talk(Some(p))];
        let named = print.into_iter().flat_map(|p| named.map(|thing: fn(Print) -> Thing| thing(p)));
        let key = path.strip_prefix("/by/").and_then(|name| PublicKey::read(name.strip_suffix(".json")?)).map(Newest);
        plain.chain(named).chain(key).find(|thing| thing.path() == path)
    }
    /// The path to ask for it.
    pub fn path(self) -> String {
        match self {
            Thing::Home => "/".into(),
            Thing::Part(path) => path.into(),
            Thing::Who => "/who".into(),
            Thing::Line(None) => "/line".into(),
            Thing::Line(Some(print)) => format!("/line/{print}"),
            Thing::Newest(key) => format!("/by/{key}.json"),
            Thing::State => "/state".into(),
            Thing::Works => "/works".into(),
            Thing::Places => "/places".into(),
            Thing::Work(print) => format!("/work/{print}"),
            Thing::File(print) => format!("/f/{print}"),
            Thing::Verified(print) => format!("/verified/{print}"),
            Thing::Have(print) => format!("/have/{print}"),
            Thing::Pair(print) => format!("/pair/{print}"),
            Thing::Meet(says) => format!("/meet/{says}"),
            Thing::Met(proof) => format!("/met/{proof}"),
            Thing::Talk(None) => "/talk".into(),
            Thing::Talk(Some(id)) => format!("/talk/{id}"),
        }
    }
    /// Named after its own bytes, so it can be kept for ever.
    pub const fn forever(self) -> bool {
        matches!(self, Thing::File(_))
    }
}

cases! {
    /// Who's asking. It's worked out once, before anything is answered.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Caller {
        Stranger => "Nobody we know. They hear the same no to everything, so they can't tell what's here or whose it is.",
        Pairing => "Somebody with a pairing link. It's good for one thing.",
        Member => "Somebody in one of your communities. They reach what's said there, and nothing on the shelf.",
        Guest => "Somebody who was invited, or anybody at all if the shelf is public.",
        Mine => "One of your own devices.",
        Owner => "You, on this computer, with the secret that shows it.",
    }
}
/// One request that made sense.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Request {
    /// What they want, if it's something we could have.
    pub thing: Option<Thing>,
    /// Where to carry on from, in a long list.
    pub after: String,
    /// They're giving us something this long: a note for one of your other devices, where you are, or something said.
    pub gives: Option<u64>,
    /// Skip this many bytes, because they already have them.
    pub from: u64,
    /// They want to know about it, not have it.
    pub only_head: bool,
    /// They say nobody is waiting for it. That can only get them less, never more.
    pub idle: bool,
    /// They'll ask for something else afterwards.
    pub stay: bool,
    /// The website whose page is asking, if one is. A browser says so, and the page can't change it.
    pub site: Option<String>,
}
impl Request {
    /// What they may have. The owner's own screens are for your own page, not for a website you let in.
    pub fn may(&self, caller: Caller) -> Option<Thing> {
        let owner = caller == Caller::Owner && self.sees_all(caller);
        self.thing.filter(|thing| match thing {
            Thing::State | Thing::Works | Thing::Places | Thing::Work(_) => owner,
            Thing::Verified(_) => caller == Caller::Mine && !self.only_head && self.from == 0,
            Thing::Pair(_) => caller == Caller::Pairing,
            Thing::Meet(_) | Thing::Met(_) => false, // engine/src/typed.rs hears these first
            Thing::Line(_) => caller != Caller::Stranger,
            Thing::Talk(_) => caller == Caller::Member,
            Thing::Newest(_) if self.gives.is_some() => caller == Caller::Mine,
            _ => matches!(caller, Caller::Guest | Caller::Mine | Caller::Owner),
        })
    }
    /// Whether they see what's kept private too: only you, and your own devices.
    pub fn sees_all(&self, caller: Caller) -> bool {
        caller == Caller::Mine || caller == Caller::Owner && self.site.is_none()
    }
}
/// What gets an answer at all. A stranger hears the same whatever they said, so the way they're refused tells them nothing.
pub fn admit(heard: Result<Request, Refusal>, caller: Caller) -> Result<Request, Refusal> {
    if caller == Caller::Stranger { Err(Refusal::NotHere) } else { heard }
}
cases! {
    /// Why a request was turned away. The text is the first line of the reply.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Refusal {
        Nonsense => "It isn't HTTP.",
        WrongName => "It came through a name that isn't ours.",
        OnlyReading => "It tried to send us something.",
        TooMuch => "It went on too long.",
        NotHere => "We don't have it.",
        Busy => "Every place is taken.",
        Later => "Nobody is waiting for it there, and sending it costs something here.",
    }
}
impl Refusal {
    /// A whole reply.
    pub fn reply(self) -> String {
        let (code, end) = match self {
            Refusal::Nonsense => ("400 Bad Request", "connection: close\r\n"),
            Refusal::WrongName => ("403 Wrong Name", "connection: close\r\n"),
            Refusal::OnlyReading => ("405 Only Reading", "connection: close\r\n"),
            Refusal::TooMuch => ("431 Too Much", "connection: close\r\n"),
            Refusal::NotHere => ("404 Not Here", ""),
            Refusal::Busy => ("503 Busy", "retry-after: 1\r\nconnection: close\r\n"),
            Refusal::Later => ("503 Later", "ferry-later: 1\r\nconnection: close\r\n"),
        };
        // The same words as a good reply has, so a website can't learn from which one it was.
        format!("HTTP/1.1 {code}\r\ncontent-length: 0\r\n{ALOOF}{end}\r\n")
    }
}

/// Where the top of a message ends. `seen` bytes were already looked at, so a slow sender can't make us start again.
pub fn end(so_far: &[u8], seen: usize) -> Option<usize> {
    let from = seen.saturating_sub(3);
    let found = so_far.get(from..)?.array_windows().position(|w| w == b"\r\n\r\n")?;
    from.checked_add(found)?.checked_add(4)
}
fn field<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let mut fields = head.split("\r\n").skip(1).filter_map(|line| line.split_once(':'));
    fields.find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
}

/// Accept IP addresses and local names. The owner's page only accepts loopback hosts to prevent DNS rebinding.
pub fn welcome(host: &str, owner: bool) -> bool {
    let name = match host.strip_prefix('[').and_then(|v6| v6.split_once(']')) {
        Some((inside, _)) => inside,
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    let name = name.to_ascii_lowercase();
    match name.parse::<IpAddr>() {
        Ok(at) => !owner || at.is_loopback(),
        Err(_) => name == "localhost" || (!owner && name.ends_with(".local")),
    }
}

/// Check the host and any required path secret. A local connection alone never proves ownership.
pub fn request(head: &[u8], pass: Option<&str>, owner: bool) -> Result<Request, Refusal> {
    let head = core::str::from_utf8(head).map_err(|_| Refusal::Nonsense)?;
    let first: Vec<&str> = head.split("\r\n").next().unwrap_or("").split(' ').collect();
    let &[method, path, version] = first.as_slice() else { return Err(Refusal::Nonsense) };
    let long = field(head, "content-length").filter(|n| *n != "0");
    let gives = (method == "PUT").then(|| long?.parse().ok()).flatten();
    let odd = long.is_some() || !matches!(method, "GET" | "HEAD");
    if odd && gives.is_none() || field(head, "transfer-encoding").is_some() {
        return Err(Refusal::OnlyReading);
    }
    let Some(host) = field(head, "host").filter(|host| welcome(host, owner)) else { return Err(Refusal::WrongName) };
    // Our own page isn't somebody else's website.
    let site = field(head, "origin").filter(|site| site.strip_prefix("http://") != Some(host));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let thing = pass.map_or(Some(path), |pass| path.strip_prefix('/')?.strip_prefix(pass)).and_then(Thing::read);
    let after = query.split('&').find_map(|pair| pair.strip_prefix("after=")).unwrap_or("");
    let from = field(head, "range").and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok());
    let close = field(head, "connection").is_some_and(|c| c.eq_ignore_ascii_case("close"));
    if gives.is_some() && !matches!(thing, Some(Thing::Newest(_) | Thing::Places | Thing::Talk(_))) {
        return Err(Refusal::OnlyReading);
    }
    Ok(Request {
        thing,
        gives,
        after: after.into(),
        from: from.unwrap_or(0),
        only_head: method == "HEAD",
        idle: field(head, "ferry-idle") == Some("1"),
        stay: version == "HTTP/1.1" && !close,
        site: site.map(Into::into),
    })
}

/// Reply headers and starting byte. Browsers restrict access to the owner's allowed `sites`.
pub fn reply(asked: &Request, thing: Thing, kind: &str, size: u64, sites: &[String]) -> (String, u64) {
    let from = if asked.from < size { asked.from } else { 0 };
    let long = size.saturating_sub(from);
    let (code, part) = if from > 0 {
        ("206 Partial Content", format!("content-range: bytes {from}-{}/{size}\r\n", size.saturating_sub(1)))
    } else {
        ("200 OK", String::new())
    };
    let keep = if thing.forever() { "public, max-age=31536000, immutable" } else { "no-cache" };
    // Our own page may run our own code, WebAssembly included, and talk to this ferry. Nothing else may do anything.
    let policy = if thing == Thing::Home {
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src blob:; font-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    } else {
        "default-src 'none'; sandbox"
    };
    let open = asked.site.as_ref().filter(|site| sites.contains(site)).map_or(String::new(), |site| {
        format!("access-control-allow-origin: {site}\r\naccess-control-expose-headers: content-range\r\n")
    });
    let head = format!(
        "HTTP/1.1 {code}\r\n\
         content-type: {kind}\r\n\
         content-length: {long}\r\n\
         accept-ranges: bytes\r\n\
         x-content-type-options: nosniff\r\n\
         referrer-policy: no-referrer\r\n\
         cache-control: {keep}\r\n\
         content-security-policy: {policy}\r\n\
         {ALOOF}{open}{part}\r\n"
    );
    (head, from)
}

/// The words to ask another ferry for something, from byte `from` on.
pub fn ask(thing: Thing, host: &str, from: u64) -> String {
    let part = if from > 0 { format!("range: bytes={from}-\r\n") } else { String::new() };
    format!("GET {} HTTP/1.1\r\nhost: {host}\r\n{part}\r\n", thing.path())
}
/// The same, for something nobody is waiting for. Another ferry of yours may say no while sending costs something. One that
/// doesn't know these words sends it.
pub fn ask_idly(thing: Thing, host: &str, from: u64) -> String {
    let mut words = ask(thing, host, from);
    words.insert_str(words.len().saturating_sub(2), "ferry-idle: 1\r\n");
    words
}
/// The words to give another ferry of yours what's new, before the `size` bytes of it.
pub fn give(thing: Thing, host: &str, size: u64) -> String {
    format!("PUT {} HTTP/1.1\r\nhost: {host}\r\ncontent-length: {size}\r\n\r\n", thing.path())
}
cases! {
    /// What another ferry's reply says, before any of the bytes.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Heard {
        Here(u64, u64) => "Where they start, and how many are coming.",
        Full => "It has too many guests, or it's paused. Ask again soon.",
        Later => "It has it, and sends it once that costs nothing. We said nobody is waiting.",
        Missing => "It doesn't have that.",
    }
}
/// Read the range and length, bounded by `most`. A full reply always starts at zero.
pub fn answer(head: &[u8], from: u64, most: u64) -> Sure<Heard> {
    let head = core::str::from_utf8(head).map_err(|_| Fault::Damaged)?;
    let long: u64 = field(head, "content-length").and_then(|n| n.parse().ok()).ok_or(Fault::Damaged)?;
    let start = match head.split(' ').nth(1) {
        Some("200") => 0,
        Some("206") if field(head, "content-range").is_some_and(|r| r.starts_with(&format!("bytes {from}-"))) => from,
        Some("206") => return Err(Fault::Damaged),
        Some("503") if field(head, "ferry-later") == Some("1") => return Ok(Heard::Later),
        Some("503") => return Ok(Heard::Full),
        _ => return Ok(Heard::Missing),
    };
    start.checked_add(long).filter(|end| *end <= most).ok_or(Fault::TooBig)?;
    Ok(Heard::Here(start, long))
}

/// Whether the other end of a private device line accepts compact pushes.
pub fn compact_push(head: &[u8]) -> bool {
    core::str::from_utf8(head).ok().and_then(|s| field(s, "ferry-push")) == Some("cbor-2")
}

/// A paired reader can send compact facts after asking for the notice or one of its pieces.
pub fn device_reply(asked: &Request, thing: Thing, caller: Caller, size: u64) -> (String, u64) {
    let (mut head, from) = reply(asked, thing, "application/octet-stream", size, &[]);
    if caller == Caller::Mine && asked.gives.is_none() && matches!(thing, Thing::Newest(_) | Thing::File(_)) {
        head.insert_str(head.len().saturating_sub(2), "ferry-push: cbor-2\r\n");
    }
    (head, from)
}
