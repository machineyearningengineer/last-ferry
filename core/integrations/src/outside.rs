//! Being reached from another home: what a router may answer, and the few things a home and its helper say to each other.
//! No network here. Every reply comes from another machine, so it's read whole or not at all.
use core::net::Ipv4Addr;

/// How long a router keeps a way in open, in seconds. It's asked again at half time, so it closes soon after Ferry stops.
pub const WAY_LASTS: u32 = 3600;

/// Whether anybody on the internet could call this address. A router that has any other is behind a second one.
pub fn on_the_internet(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || a == 0
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a, b, c) == (192, 0, 0))
}

/// NAT-PMP (RFC 6886): what's your address on the internet?
pub fn ask_address() -> [u8; 2] {
    [0, 0]
}
/// Let calls to `outside` through to us at `inside`. No seconds closes it again.
pub fn ask_way(inside: u16, outside: u16, seconds: u32) -> [u8; 12] {
    let ([a, b], [c, d], [e, f, g, h]) = (inside.to_be_bytes(), outside.to_be_bytes(), seconds.to_be_bytes());
    [0, 2, 0, 0, a, b, c, d, e, f, g, h]
}
/// The router's address on the internet, or what it thinks that is.
pub fn address(reply: &[u8]) -> Option<Ipv4Addr> {
    match *reply {
        [0, 128, 0, 0, _, _, _, _, a, b, c, d] => Some(Ipv4Addr::new(a, b, c, d)),
        _ => None,
    }
}
/// What a router said about a way in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapReply {
    /// It's open, at a port the router chose, for this long.
    Open {
        /// The port outside.
        port: u16,
        /// How long it lasts.
        seconds: u32,
    },
    /// It said no, and this is its number for why.
    Refused(u16),
}
/// Only an answer about the port we asked for.
pub fn map_reply(reply: &[u8], inside: u16) -> Option<MapReply> {
    let &[0, 130, no, why, _, _, _, _, a, b, c, d, e, f, g, h] = reply else { return None };
    if u16::from_be_bytes([a, b]) != inside {
        return None;
    }
    let (why, port) = (u16::from_be_bytes([no, why]), u16::from_be_bytes([c, d]));
    let seconds = u32::from_be_bytes([e, f, g, h]);
    match why {
        0 if port == 0 || seconds == 0 => None,
        0 => Some(MapReply::Open { port, seconds }),
        why => Some(MapReply::Refused(why)),
    }
}

/// UPnP: is there a router here? Every version of one answers to this.
pub fn search() -> &'static str {
    "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\n\
     ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n"
}
/// Where the router describes itself. It can only send us to itself, so nobody on the network can point us at something else.
pub fn place_of(reply: &[u8], from: Ipv4Addr) -> Option<&str> {
    let reply = core::str::from_utf8(reply).ok()?;
    let mut lines = reply.split("\r\n");
    if !lines.next()?.starts_with("HTTP/1.1 200") {
        return None;
    }
    let at = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("location").then(|| value.trim())
    })?;
    (!on_the_internet(from) && is_at(at, from)).then_some(at)
}
/// Whether a link is to this very address, in the plainest form there is.
pub fn is_at(link: &str, ip: Ipv4Addr) -> bool {
    let Some((host, path)) = link.strip_prefix("http://").and_then(|rest| rest.split_once('/')) else { return false };
    let (host, port) = host.split_once(':').unwrap_or((host, "80"));
    host.parse() == Ok(ip)
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != 0)
        && path.bytes().all(|b| b.is_ascii_graphic())
}

/// How long every frame is. There's no length to lie about.
pub const SIZE: usize = 64;
/// All a home and its helper ever say, once each has proved who it is. None of it is about a shelf.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    /// Home: keep my place. It's a secret only this home has, so nobody else can take it.
    Join([u8; 32]),
    /// Home: I'm still here.
    Here,
    /// Helper: people can reach you at this port.
    Open(u16),
    /// Helper: there's no place left.
    Full,
    /// Helper: somebody's calling. Call back with this ticket. The rest tells callers apart without saying who they are.
    Ring([u8; 32], [u8; 16]),
    /// Helper: are you still there?
    Still,
}
impl Frame {
    /// To send.
    pub fn write(&self) -> [u8; SIZE] {
        let mut raw = [0; SIZE];
        let (kind, a, b): (u8, &[u8], &[u8]) = match self {
            Frame::Join(secret) => (1, secret, &[]),
            Frame::Here => (2, &[], &[]),
            Frame::Open(port) => (3, &port.to_be_bytes(), &[]),
            Frame::Full => (4, &[], &[]),
            Frame::Ring(ticket, who) => (5, ticket, who),
            Frame::Still => (6, &[], &[]),
        };
        for (to, from) in raw.iter_mut().zip([kind].iter().chain(a).chain(b)) {
            *to = *from;
        }
        raw
    }
    /// Anything that isn't exactly one of these is nothing.
    pub fn read(raw: &[u8]) -> Option<Frame> {
        let (kind, rest) = raw.split_first()?;
        let (some, more) = rest.split_first_chunk::<32>()?;
        let frame = match kind {
            1 => Frame::Join(*some),
            2 => Frame::Here,
            3 => Frame::Open(u16::from_be_bytes(*some.first_chunk()?)),
            4 => Frame::Full,
            5 => Frame::Ring(*some, *more.first_chunk()?),
            6 => Frame::Still,
            _ => return None,
        };
        (frame != Frame::Open(0) && frame.write() == raw).then_some(frame)
    }
}

/// How a home starts when it calls back for somebody. A private line never starts like this.
pub const BACK: &[u8; 16] = b"ferry calls back";
/// Calling back, with the ticket.
pub fn back(ticket: [u8; 32]) -> [u8; 48] {
    let mut raw = [0; 48];
    for (to, from) in raw.iter_mut().zip(BACK.iter().chain(&ticket)) {
        *to = *from;
    }
    raw
}
/// The ticket somebody called back with.
pub fn ticket(raw: &[u8]) -> Option<[u8; 32]> {
    raw.strip_prefix(BACK)?.try_into().ok()
}
