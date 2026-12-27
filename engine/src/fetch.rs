//! Asks a server of comics for its catalogue and its files, over the ordinary web.
//!
//! What's in an address may be a password, because Kavita puts one there. So no address is ever in what this says when
//! something goes wrong, and your name and password only go to the server you gave them for. Other ferries are asked in
//! `line.rs`, which trusts nobody's certificates.
mod progress;

use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fmt,
    io::{self, Read},
    net::IpAddr,
    sync::Arc,
    time::Duration,
};
use ureq::{
    Agent, Body, Error,
    config::Config,
    http::{Response, Uri},
    tls::{RootCerts, TlsConfig},
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

/// The biggest catalogue page worth reading.
const PAGE: u64 = 8 << 20;
/// How often a server may send us on.
const HOPS: usize = 4;
/// What the server's own address is short for, inside what Ferry remembers.
const HOME: char = '~';

/// Why there's no answer.
#[derive(Debug)]
pub(crate) enum Fail {
    /// It wants a name and password, or didn't like the ones it got.
    Login,
    /// It answered, and there's nothing there.
    Nothing,
    Said(String),
}
impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Fail::Login => "The server doesn't let Ferry in. Connect it again with the right name and password",
            Fail::Nothing => "The server says there's nothing there any more",
            Fail::Said(why) => why,
        })
    }
}
impl std::error::Error for Fail {}
fn said(why: &str) -> Fail {
    Fail::Said(why.into())
}

/// Whether this is at home: this computer, your own network, or a private one like Tailscale's.
fn near(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_private() || ip.is_loopback() || ip.is_link_local() || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}
/// It would have gone over the internet for anybody to read.
#[derive(Debug)]
struct Open;
impl fmt::Display for Open {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("not private")
    }
}
impl std::error::Error for Open {}
/// Finds where a name leads, each time it's called. Without https, that has to be at home.
#[derive(Debug, Default)]
struct Finder(DefaultResolver);
impl Resolver for Finder {
    fn resolve(&self, to: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, Error> {
        // The computer says a name leads nowhere in its own way, which only looks like any other trouble.
        let all = self.0.resolve(to, config, timeout).map_err(|e| match e {
            Error::Io(_) => Error::HostNotFound,
            e => e,
        })?;
        if to.scheme_str() != Some("https") && !all.iter().all(|at| near(at.ip())) {
            return Err(Error::Other(Box::new(Open)));
        }
        Ok(all)
    }
}
/// What's wrong with a private line. It's only made once we're talking, so it comes as trouble with the connection.
fn private(e: &io::Error) -> Option<&rustls::Error> {
    e.get_ref()?.downcast_ref()
}
/// In our own words, because the library's can have the address in them.
fn why(e: &Error) -> Fail {
    said(match e {
        Error::Other(e) if e.is::<Open>() => {
            "That address isn't on your own network, so anybody on the way could read what you send. Use one that starts with https://"
        }
        Error::HostNotFound => "Ferry can't find a computer with that name. Check the address, and that you're online",
        Error::Timeout(_) => "The server took too long to answer",
        Error::Io(e) if matches!(private(e), Some(rustls::Error::InvalidCertificate(_))) => {
            "This device doesn't trust the server's certificate, so Ferry sent it nothing. If you made the certificate yourself, add it to this device first"
        }
        Error::Io(e) if private(e).is_some() => {
            "Ferry couldn't make a private line to the server. At home, its address may start with http:// instead of https://"
        }
        Error::Http(_) | Error::BadUri(_) => "That isn't an address Ferry understands",
        Error::Protocol(_) | Error::LargeResponseHeader(..) => {
            "Whatever is at that address doesn't answer like a website"
        }
        _ => "Ferry can't reach the server. Is it on, and on the same network?",
    })
}

/// One file, as it's sent.
pub(crate) struct Sent {
    /// What the server calls it.
    pub(crate) name: Option<String>,
    pub(crate) bytes: Option<u64>,
    pub(crate) body: Box<dyn Read>,
}
/// One server, and how to ask it.
pub(crate) struct Line {
    agent: Agent,
    /// `https://comics.example:8080`
    origin: String,
    host: String,
    /// The path you connected.
    path: String,
    login: Option<String>,
    bound: bool,
    direct: bool,
}
impl Line {
    pub(crate) fn new(address: &str, login: Option<(&str, &str)>) -> Result<Line, Fail> {
        let odd = || said("That isn't an address Ferry understands. It looks like http://192.168.1.20:25600");
        let address = address.trim();
        let whole = if address.contains("://") { address.to_string() } else { format!("http://{address}") };
        let to: Uri = whole.split('#').next().and_then(|a| a.parse().ok()).ok_or_else(odd)?;
        let (scheme, at) = (to.scheme_str().ok_or_else(odd)?, to.authority().ok_or_else(odd)?);
        if !matches!(scheme, "http" | "https") || at.host().is_empty() {
            return Err(odd());
        }
        if at.as_str().contains('@') {
            return Err(said("Leave the name and password out of the address. Ferry asks for them on their own"));
        }
        let crypto = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls =
            TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).unversioned_rustls_crypto_provider(crypto);
        let some = |n| Some(Duration::from_secs(n));
        let config = Config::builder()
            .tls_config(tls.build())
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .proxy(None)
            .user_agent("ferry")
            .timeout_resolve(some(10))
            .timeout_connect(some(10))
            .timeout_recv_response(some(60))
            .timeout_per_read(some(60));
        Ok(Line {
            agent: Agent::with_parts(config.build(), DefaultConnector::default(), Finder::default()),
            origin: format!("{scheme}://{at}"),
            host: at.host().to_ascii_lowercase(),
            path: to.path_and_query().map_or("/", |p| p.as_str()).to_string(),
            bound: false,
            direct: false,
            login: login.map(|(user, password)| format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))),
        })
    }
    /// A chosen server may use links on its approved origin only. A direct profile refuses redirects altogether.
    pub(crate) fn connected(mut self, direct: bool) -> Self {
        self.bound = direct || self.login.is_some() || self.path.contains("/api/opds/");
        self.direct = direct;
        self
    }
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }
    /// All of it. Only for the file that remembers it, because there may be a key in it.
    pub(crate) fn address(&self) -> String {
        format!("{}{}", self.origin, self.path)
    }
    /// The computer it's on.
    pub(crate) fn host(&self) -> &str {
        &self.host
    }
    /// The path you connected, or nothing if there was only a name.
    pub(crate) fn path(&self) -> &str {
        self.path.trim_end_matches('/')
    }
    /// The same server, somewhere else on it.
    pub(crate) fn at(self, path: &str) -> Line {
        Line { path: path.into(), ..self }
    }
    /// A path without what you connected, which may have a key in it.
    pub(crate) fn short(&self, path: &str) -> String {
        let rest = path.strip_prefix(self.path()).filter(|rest| rest.is_empty() || rest.starts_with(['/', '?']));
        rest.filter(|_| !self.path().is_empty()).map_or_else(|| path.into(), |rest| format!("{HOME}{rest}"))
    }
    pub(crate) fn whole(&self, short: &str) -> String {
        short.strip_prefix(HOME).map_or_else(|| short.into(), |rest| format!("{}{rest}", self.path()))
    }
    /// Credential-bearing connections require the selected scheme, host and port.
    /// Older public catalogues can advertise a proxy’s internal port. Always send to the chosen origin.
    pub(crate) fn follow(&self, from: &str, link: &str) -> Option<String> {
        let link = link.trim().split('#').next().unwrap_or("");
        let current = self.origin.split_once("://")?.0;
        let whole = if link.starts_with("//") { format!("{current}:{link}") } else { link.to_string() };
        if let Some((scheme, rest)) = whole.split_once("://").filter(|(scheme, _)| !scheme.contains(['/', '?'])) {
            let (at, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
            if self.bound && !format!("{scheme}://{at}").eq_ignore_ascii_case(&self.origin) {
                return None;
            }
            let host = at.parse::<ureq::http::uri::Authority>().ok()?.host().to_ascii_lowercase();
            let ours = matches!(scheme, "http" | "https") && host == self.host;
            return ours.then(|| clean(if path.is_empty() { "/" } else { path }));
        }
        let before = link.split(['/', '?']).next().unwrap_or("");
        if link.starts_with('/') {
            Some(clean(link))
        } else if link.is_empty() || before.contains(':') {
            None
        } else if link.starts_with('?') {
            Some(clean(&format!("{}{link}", from.split('?').next().unwrap_or("/"))))
        } else {
            let from = from.split('?').next().unwrap_or("/");
            let mut dirs: Vec<&str> = from.rsplit_once('/').map_or("", |(dir, _)| dir).split('/').collect();
            let mut rest = link;
            while let Some((step, more)) = rest.split_once('/').filter(|(step, _)| matches!(*step, "." | "..")) {
                if step == ".." && dirs.len() > 1 {
                    dirs.pop();
                }
                rest = more;
            }
            Some(clean(&format!("{}/{rest}", dirs.join("/"))))
        }
    }
    fn ask(&self, path: &str) -> Result<Response<Body>, Fail> {
        let mut path = path.to_string();
        for _ in 0..=HOPS {
            let mut asked = self.agent.get(format!("{}{path}", self.origin));
            if let Some(login) = &self.login {
                asked = asked.header("Authorization", login);
            }
            let got = asked.call().map_err(|e| why(&e))?;
            let header = |name| got.headers().get(name).and_then(|v| v.to_str().ok());
            match got.status().as_u16() {
                200 => return Ok(got),
                401 | 403 => return Err(Fail::Login),
                // Suwayomi says this instead when it doesn't know you.
                404 if header("www-authenticate").is_some() => return Err(Fail::Login),
                404 | 410 => return Err(Fail::Nothing),
                301 | 302 | 303 | 307 | 308 if self.direct => {
                    return Err(said("This catalogue redirected the request. Check the private OPDS link"));
                }
                301 | 302 | 303 | 307 | 308 => {
                    let to = header("location").and_then(|to| self.follow(&path, to));
                    path = to.ok_or_else(|| said("The server sent Ferry to another website, so it stopped there"))?;
                }
                n => return Err(Fail::Said(format!("The server has a problem of its own (it said {n})"))),
            }
        }
        Err(said(
            "The server keeps sending Ferry in circles. If its address starts with https://, connect it with that",
        ))
    }
    /// Asks a question that's too long for an address.
    pub(crate) fn post(&self, path: &str, json: &str) -> Result<Vec<u8>, Fail> {
        let asked = self.agent.post(format!("{}{path}", self.origin)).header("Content-Type", "application/json");
        let got = asked.send(json).map_err(|e| why(&e))?;
        match got.status().as_u16() {
            200 => whole(got.into_body()),
            401 | 403 => Err(Fail::Login),
            404 => Err(Fail::Nothing),
            429 => Err(said("It has been asked too much. Try again in a minute")),
            n => Err(Fail::Said(format!("The server has a problem of its own (it said {n})"))),
        }
    }
    /// One page of a catalogue.
    pub(crate) fn page(&self, path: &str) -> Result<Vec<u8>, Fail> {
        whole(self.ask(path)?.into_body())
    }
    pub(crate) fn file(&self, path: &str) -> Result<Sent, Fail> {
        let got = self.ask(path)?;
        let name = got.headers().get("content-disposition").and_then(|v| named(v.as_bytes()));
        let body = got.into_body();
        Ok(Sent { name, bytes: body.content_length(), body: Box::new(body.into_reader()) })
    }
}
/// An answer, if it ends before it's too long to be one.
fn whole(body: Body) -> Result<Vec<u8>, Fail> {
    let mut raw = vec![];
    let cut = |_| said("The server stopped halfway through its answer");
    body.into_reader().take(PAGE + 1).read_to_end(&mut raw).map_err(cut)?;
    if raw.len() as u64 > PAGE { Err(said("The server's list is too long to read")) } else { Ok(raw) }
}
/// Only letters that belong in an address.
fn clean(path: &str) -> String {
    let fine =
        |b: u8| b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}');
    path.bytes().map(|b| if fine(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Words, as they're written in an address.
pub(crate) fn written(words: &str) -> String {
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    words.bytes().map(|b| if fine(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}
/// What `%20` and the like stand for.
pub(crate) fn plainly(text: &str) -> String {
    let (mut out, mut rest) = (vec![], text.as_bytes());
    while let Some((first, more)) = rest.split_first() {
        let code = more.get(..2).filter(|_| *first == b'%').and_then(|two| std::str::from_utf8(two).ok());
        let byte = code.filter(|two| !two.starts_with('+')).and_then(|two| u8::from_str_radix(two, 16).ok());
        out.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { more.get(2..).unwrap_or_default() } else { more };
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// The file's name, from the header that says what to save it as.
fn named(header: &[u8]) -> Option<String> {
    let header = String::from_utf8_lossy(header);
    let field = |name: &str| {
        let at = header.to_ascii_lowercase().find(name)? + name.len();
        let rest = header.get(at..)?.trim_start();
        let quoted = rest.strip_prefix('"').and_then(|rest| rest.split('"').next());
        Some(quoted.unwrap_or_else(|| rest.split(';').next().unwrap_or("").trim()).to_string())
    };
    let any = field("filename*=").and_then(|v| Some(plainly(v.split_once("''")?.1)));
    // Some write another alphabet as `=?UTF-8?Q?…?=`, which only email understands.
    any.or_else(|| field("filename=").filter(|v| !v.starts_with("=?"))).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(address: &str) -> Line {
        Line::new(address, Some(("mira", "secret"))).unwrap()
    }
    #[test]
    fn signed_in_catalogues_only_accept_the_chosen_origin() {
        let address = "https://shelf.invalid:8443/api/opds/EXAMPLE_KEY";
        for line in [to(address).connected(false), Line::new(address, None).unwrap().connected(false)] {
            for link in ["http://shelf.invalid:8443/a", "//shelf.invalid:8123/a", "https://shelf.invalid/a"] {
                assert_eq!(line.follow(line.path(), link), None);
            }
            assert_eq!(line.follow(line.path(), "//shelf.invalid:8443/a").as_deref(), Some("/a"));
        }
    }
    #[test]
    fn links_only_lead_to_the_server_you_connected() {
        let line = to("https://Comics.example:8443/api/opds/KEY");
        let from = "/api/opds/KEY/series/2?page=1";
        let leads = |link| line.follow(from, link);
        for (link, goes) in [
            ("/api/opds/KEY/a b.cbz#top", "/api/opds/KEY/a%20b.cbz"),
            ("http://comics.example/opds/x?y=1", "/opds/x?y=1"),
            ("//comics.example/x", "/x"),
            ("https://comics.example", "/"),
            ("?page=2", "/api/opds/KEY/series/2?page=2"),
            ("3", "/api/opds/KEY/series/3"),
            ("./3?at=http://elsewhere.example/", "/api/opds/KEY/series/3?at=http://elsewhere.example/"),
            ("../../../../../up", "/up"),
        ] {
            assert_eq!(leads(link).as_deref(), Some(goes), "{link}");
        }
        for link in [
            "https://elsewhere.example/x",
            "//elsewhere.example/x",
            "ftp://comics.example/x",
            "data:text/plain,hello",
            "https://comics.example@elsewhere.example/x",
            "https://comics.example.elsewhere.example/x",
            "",
        ] {
            assert_eq!(leads(link), None, "{link}");
        }
    }
    #[test]
    fn a_key_in_the_address_is_left_out_of_what_is_remembered() {
        let line = to("http://10.0.0.2:5000/api/opds/KEY/");
        for path in ["/api/opds/KEY/series/2", "/api/opds/KEY?x=1", "/api/opds/KEY"] {
            assert!(!line.short(path).contains("KEY"), "{path}");
            assert_eq!(line.whole(&line.short(path)), path);
        }
        assert_eq!(line.short("/api/opds/KEYS"), "/api/opds/KEYS", "another path that only begins the same");
        assert_eq!(to("http://10.0.0.2").short("/opds"), "/opds");
    }
    #[test]
    fn plain_http_is_only_for_home() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.4",
            "172.16.0.1",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(near(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "100.128.0.1", "172.32.0.1", "2001:db8::1", "::ffff:8.8.8.8", "0.0.0.0"] {
            assert!(!near(ip.parse().unwrap()), "{ip}");
        }
        let Err(e) = to("http://203.0.113.7/opds").page("/opds") else { panic!("it went") };
        assert!(e.to_string().contains("https://"), "{e}");
    }
    #[test]
    fn nothing_is_sent_to_a_server_with_a_certificate_nobody_knows() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("https://{}/opds", door.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut line = rustls::ServerConnection::new(crate::tls::server().unwrap()).unwrap();
            let (mut to, mut got) = (door.accept().unwrap().0, vec![]);
            let _ = rustls::Stream::new(&mut line, &mut to).read_to_end(&mut got);
            got
        });
        let Err(e) = to(&address).page("/opds") else { panic!("it believed it") };
        assert!(e.to_string().contains("doesn't trust"), "{e}");
        assert!(server.join().unwrap().is_empty());
    }
    #[test]
    fn odd_addresses_are_refused() {
        for address in ["", "ftp://a.example", "http://", "http://mira:secret@a.example/", "a b"] {
            let Err(e) = Line::new(address, None) else { panic!("{address}") };
            assert!(!e.to_string().contains("secret"));
        }
        assert_eq!(to("nas:25600").origin, "http://nas:25600");
    }
    #[test]
    fn a_file_is_called_what_the_server_calls_it() {
        for (header, name) in [
            (
                "attachment; filename=\"=?UTF-8?Q?a?=\"; filename*=UTF-8''Harbour%20Lights%20%E2%80%93%201.cbz",
                Some("Harbour Lights – 1.cbz"),
            ),
            ("attachment; filename=\"Night; Garden 1.cbz\"", Some("Night; Garden 1.cbz")),
            ("attachment; filename=plain.cbz; size=4", Some("plain.cbz")),
            ("attachment; filename=\"=?UTF-8?Q?a?=\"", None),
            ("inline", None),
        ] {
            assert_eq!(named(header.as_bytes()).as_deref(), name, "{header}");
        }
        assert_eq!(plainly("100% %4 %zz %+1"), "100% %4 %zz %+1");
    }
}
