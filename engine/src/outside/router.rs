//! Asks the router at home to let calls through to one port: NAT-PMP first, then UPnP. Routers know one, both or neither.
//!
//! Anything on the network can answer instead of the router, so nothing it says is trusted further than it has to be. It's
//! given a few seconds and a few kilobytes, it can only send us to itself, and the worst it can do is not help.
use super::{Now, random};
use crate::R;
use ferry_integrations::outside::{
    MapReply, WAY_LASTS, address, ask_address, ask_way, is_at, map_reply, on_the_internet, place_of, search,
};
use roxmltree::{Document, Node};
use std::{
    collections::BTreeSet,
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    time::{Duration, Instant},
};
use ureq::{Agent, Body, http::Response};

/// How long to listen for routers.
const LISTEN: Duration = Duration::from_millis(2500);
/// How long a router may take over one question.
const PATIENCE: Duration = Duration::from_secs(4);
/// The most a router may say about itself.
const PAGE: u64 = 128 << 10;
/// How many of whatever answers are asked. A home has one router, or two.
const ROUTERS: usize = 4;
/// How many ports to try when somebody else here has the one we want.
const PORTS: usize = 4;
/// The services that open a way in.
const SERVICES: [&str; 3] = [
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANIPConnection:2",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];

/// Who to ask.
pub(super) struct Router {
    me: Ipv4Addr,
    pmp: Vec<SocketAddrV4>,
    upnp: Vec<SocketAddrV4>,
}
/// Who let us through, so they can be told when we've finished.
#[derive(Debug)]
enum Kind {
    /// This computer has an address of its own on the internet.
    Open,
    Pmp(SocketAddrV4),
    Upnp {
        control: String,
        service: &'static str,
    },
}
/// A way in. The router closes it itself within an hour if nobody asks again.
#[derive(Debug)]
pub(super) struct Way {
    kind: Kind,
    inside: u16,
    pub(super) port: u16,
    ip: Ipv4Addr,
}
impl Way {
    pub(super) fn at(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }
    /// Tells the router to stop. Not for a way that was only asked for again.
    pub(super) fn close(&self) {
        match &self.kind {
            Kind::Open => {}
            // Closing is asking for no time at all, at no port.
            Kind::Pmp(at) => drop(pmp(*at, &ask_way(self.inside, 0, 0), |_| Some(()))),
            Kind::Upnp { control, service } => {
                let what = format!(
                    "<NewRemoteHost></NewRemoteHost><NewExternalPort>{}</NewExternalPort><NewProtocol>TCP</NewProtocol>",
                    self.port
                );
                let _ = soap(control, service, "DeletePortMapping", &what);
            }
        }
    }
}

/// The router's own address, where Linux says it. Anywhere else, the two that nearly every router uses.
fn gateways(me: Ipv4Addr) -> BTreeSet<Ipv4Addr> {
    let routes = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    let mut all: BTreeSet<_> = routes
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace().skip(1);
            let (to, by) = (parts.next()?, parts.next()?);
            let by = u32::from_str_radix(by, 16).ok().filter(|by| to == "00000000" && *by != 0)?;
            Some(Ipv4Addr::from(by.to_le_bytes()))
        })
        .collect();
    if all.is_empty() {
        let [a, b, c, _] = me.octets();
        all.extend([1, 254].map(|d| Ipv4Addr::new(a, b, c, d)));
    }
    all.retain(|ip| *ip != me && !on_the_internet(*ip));
    all.into_iter().take(ROUTERS).collect()
}
impl Router {
    pub(super) fn near(me: Ipv4Addr) -> Router {
        let all = gateways(me);
        let to = |port| all.iter().map(move |ip| SocketAddrV4::new(*ip, port));
        // Everybody, then the router by name. Some phones may not ask everybody.
        let upnp = [SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900)].into_iter().chain(to(1900)).collect();
        Router { me, pmp: to(5351).collect(), upnp }
    }
    /// Lets calls to `want` outside through to us at `inside`, or to another port if that one is taken.
    pub(super) fn open(&self, inside: u16, want: u16) -> Result<Way, Now> {
        if on_the_internet(self.me) {
            return Ok(Way { kind: Kind::Open, inside, port: inside, ip: self.me });
        }
        // A router that only has a private address can open a way, but it leads nowhere. That's worth knowing.
        let mut why = Now::Shut;
        for at in &self.pmp {
            match by_pmp(*at, inside, want) {
                Ok(way) => return Ok(way),
                Err(Now::Second) => why = Now::Second,
                Err(_) => {}
            }
        }
        for about in self.search() {
            match self.by_upnp(&about, inside, want) {
                Ok(way) => return Ok(way),
                Err(e) if e.is::<Behind>() => why = Now::Second,
                Err(_) => {}
            }
        }
        Err(why)
    }
    /// Where each router that answers describes itself.
    fn search(&self) -> Vec<String> {
        let Ok(s) = UdpSocket::bind((self.me, 0)) else { return vec![] };
        let (began, mut asked, mut all, mut heard) = (Instant::now(), 0, vec![], 0);
        let mut b = [0; 2048];
        while began.elapsed() < LISTEN && all.len() < ROUTERS && heard < 64 {
            // One may be lost, so it's asked twice.
            if asked == 0 || (asked == 1 && began.elapsed() > LISTEN / 3) {
                asked += 1;
                self.upnp.iter().for_each(|to| drop(s.send_to(search().as_bytes(), to)));
            }
            let _ = s.set_read_timeout(Some(if all.is_empty() { LISTEN / 6 } else { LISTEN / 12 }));
            match s.recv_from(&mut b) {
                Ok((n, SocketAddr::V4(from))) => {
                    heard += 1;
                    let at = b.get(..n).and_then(|raw| place_of(raw, *from.ip())).map(String::from);
                    all.extend(at.filter(|at| !all.contains(at)));
                }
                // Somebody answered, and nobody else has for a moment.
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) && !all.is_empty() => break,
                _ => heard += usize::from(asked > 1),
            }
        }
        all
    }
    fn by_upnp(&self, about: &str, inside: u16, want: u16) -> R<Way> {
        let (control, service) = control(about, &read(agent().get(about).call()?)?)?;
        let said = soap(&control, service, "GetExternalIPAddress", "")?;
        let ip: Ipv4Addr =
            said.ok().and_then(|xml| word(&xml, "NewExternalIPAddress")?.parse().ok()).ok_or("no address")?;
        if !on_the_internet(ip) {
            return Err(Behind.into());
        }
        let (mut port, mut lasts) = (want, WAY_LASTS);
        for _ in 0..PORTS {
            let what = format!(
                "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>TCP</NewProtocol>\
                 <NewInternalPort>{inside}</NewInternalPort><NewInternalClient>{}</NewInternalClient>\
                 <NewEnabled>1</NewEnabled><NewPortMappingDescription>Ferry</NewPortMappingDescription>\
                 <NewLeaseDuration>{lasts}</NewLeaseDuration>",
                self.me
            );
            match soap(&control, service, "AddPortMapping", &what)? {
                Ok(_) => return Ok(Way { kind: Kind::Upnp { control, service }, inside, port, ip }),
                // It only keeps a way open until it's told to stop. We do tell it.
                Err(725) => lasts = 0,
                // It wants the same number on both sides.
                Err(724) if port != inside => port = inside,
                // Somebody else here has that one.
                Err(718) => port = any_port()?,
                Err(no) => return Err(format!("the router said {no}").into()),
            }
        }
        Err("the router said no".into())
    }
}
/// A port nobody has a reason to be at.
fn any_port() -> R<u16> {
    let [a, b, ..] = random()?;
    Ok(20_000 + u16::from_be_bytes([a, b]) % 40_000)
}
/// The router has a private address too.
#[derive(Debug)]
struct Behind;
impl std::fmt::Display for Behind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("that router is behind another one")
    }
}
impl std::error::Error for Behind {}

fn by_pmp(at: SocketAddrV4, inside: u16, want: u16) -> Result<Way, Now> {
    let ip = pmp(at, &ask_address(), address).ok_or(Now::Shut)?;
    if !on_the_internet(ip) {
        return Err(Now::Second);
    }
    match pmp(at, &ask_way(inside, want, WAY_LASTS), |raw| map_reply(raw, inside)) {
        Some(MapReply::Open { port, .. }) => Ok(Way { kind: Kind::Pmp(at), inside, port, ip }),
        _ => Err(Now::Shut),
    }
}
/// Asks three times, waiting longer each time. Only whoever we asked can answer.
fn pmp<T>(to: SocketAddrV4, ask: &[u8], heard: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect(to).ok()?;
    let mut b = [0; 64];
    for wait in [250, 500, 1000].map(Duration::from_millis) {
        let until = Instant::now() + wait;
        s.send(ask).ok()?;
        while let Some(left) = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) {
            s.set_read_timeout(Some(left)).ok()?;
            match s.recv(&mut b) {
                Ok(n) => {
                    if let Some(said) = b.get(..n).and_then(&heard) {
                        return Some(said);
                    }
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => break,
                // Nothing is listening there.
                Err(_) => return None,
            }
        }
    }
    None
}

/// It never follows anybody anywhere, and never uses a proxy.
fn agent() -> Agent {
    let config = Agent::config_builder()
        .max_redirects(0)
        .max_redirects_will_error(false)
        .proxy(None)
        .http_status_as_error(false)
        .timeout_global(Some(PATIENCE))
        .build();
    Agent::new_with_config(config)
}
fn read(mut said: Response<Body>) -> R<String> {
    Ok(String::from_utf8(said.body_mut().with_config().limit(PAGE).read_to_vec()?)?)
}
fn text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.children().find(|n| n.tag_name().name() == name)?.text().map(str::trim)
}
fn word(xml: &str, name: &str) -> Option<String> {
    let all = Document::parse(xml).ok()?;
    let found = all.descendants().find(|n| n.tag_name().name() == name)?.text()?.trim().to_string();
    Some(found)
}
/// Where to ask for a way in. It has to be at the router itself.
fn control(about: &str, xml: &str) -> R<(String, &'static str)> {
    let all = Document::parse(xml)?;
    let ip = about.strip_prefix("http://").and_then(|rest| rest.split([':', '/']).next()?.parse().ok());
    let ip: Ipv4Addr = ip.ok_or("that isn't an address")?;
    let base = text(all.root_element(), "URLBase").filter(|base| !base.is_empty()).unwrap_or(about);
    let base = format!("{}/", base.split('/').take(3).collect::<Vec<_>>().join("/"));
    let service = |kind: &&'static str| {
        let node = all.descendants().find(|n| text(*n, "serviceType") == Some(*kind))?;
        let at = text(node, "controlURL")?;
        let at = if at.starts_with("http://") { at.into() } else { format!("{base}{}", at.trim_start_matches('/')) };
        is_at(&at, ip).then_some((at, *kind))
    };
    Ok(SERVICES.iter().find_map(service).ok_or("that router can't open a way in")?)
}
/// Asks for one thing. A router that says no gives a number.
fn soap(control: &str, service: &str, what: &str, inside: &str) -> R<Result<String, u32>> {
    let body = format!(
        "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{what} xmlns:u=\"{service}\">{inside}\
         </u:{what}></s:Body></s:Envelope>"
    );
    let said = agent()
        .post(control)
        .header("content-type", "text/xml; charset=\"utf-8\"")
        .header("soapaction", format!("\"{service}#{what}\""))
        .send(&body)?;
    let good = said.status().as_u16() == 200;
    let xml = read(said)?;
    Ok(if good { Ok(xml) } else { Err(word(&xml, "errorCode").and_then(|n| n.parse().ok()).unwrap_or(0)) })
}

#[cfg(test)]
mod tests;
