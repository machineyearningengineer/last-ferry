//! A publisher's folder on an ordinary web host. Nobody is there to open a private line with, so the host sees what's asked
//! for. Its certificate only says which host it is. Everything that comes is still checked against the key in the link.
use crate::{
    R,
    line::Place,
    wire::{Timed, Wire},
};
use ferry_core::{Fault, PublicKey, http, http::Thing};
use rustls::{ClientConfig, ClientConnection, StreamOwned, crypto::aws_lc_rs, pki_types::ServerName};
use std::sync::{Arc, OnceLock};
use ureq::http::Uri;

const SAFE: &str = "https://";
const HIDDEN: &str = "/.";
/// An address longer than this isn't one somebody was given.
const LONGEST: usize = 500;

/// A host as a [`Place`] keeps it: whether it's HTTPS, the computer, and the folder there. One with no folder and no HTTPS
/// is only a computer, as it always was.
struct Parts<'a> {
    safe: bool,
    on: &'a str,
    folder: &'a str,
}
fn parts(host: &str) -> Parts<'_> {
    let (safe, rest) = host.strip_prefix(SAFE).map_or((false, host), |rest| (true, rest));
    let at = rest.find('/').unwrap_or(rest.len());
    let (on, folder) = rest.split_at(at);
    Parts { safe, on, folder }
}
/// The computer to call, with its port.
pub(crate) fn computer(host: &str) -> String {
    let Parts { safe, on, .. } = parts(host);
    let port =
        on.rsplit_once(':').is_some_and(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()));
    if port { on.into() } else { format!("{on}:{}", if safe { 443 } else { 80 }) }
}
/// The words to ask for something in that folder.
pub(crate) fn ask(thing: Thing, host: &str, from: u64) -> String {
    let Parts { safe, on, folder } = parts(host);
    let words = http::ask(thing, if safe || !folder.is_empty() { on.trim_end_matches(":80") } else { on }, from);
    if folder.is_empty() { words } else { words.replacen("GET ", &format!("GET {folder}"), 1) }
}

/// What to say when a host's answer can't be used. Ferry has to hear how long a file is before it takes any of it.
pub(crate) fn why(head: &[u8], e: Fault) -> Box<dyn std::error::Error + Send + Sync> {
    let head = String::from_utf8_lossy(head).to_ascii_lowercase();
    let fine = head.split(' ').nth(1).is_some_and(|code| code.starts_with("20"));
    if fine && !head.contains("\ncontent-length:") {
        return "That web host doesn't say how long its files are, so Ferry can't check them as they come".into();
    }
    e.into()
}

/// An address somebody typed, as a [`Place`] keeps it. It goes in the first line of a request, so nothing odd is let in.
pub(crate) fn address(text: &str) -> R<String> {
    let odd = || "That isn't a web address Ferry can use. It looks like https://comics.example/mine/";
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"/-._~%:[]!$&'()*+,;=".contains(&b);
    let text = text.trim();
    if text.len() > LONGEST || !text.bytes().all(fine) {
        return Err(odd().into());
    }
    let uri: Uri = text.parse().map_err(|_| odd())?;
    let on = uri.authority().filter(|on| !on.host().is_empty()).ok_or_else(odd)?;
    let port = on.as_str().strip_prefix(on.host()).filter(|rest| rest.is_empty() || on.port_u16().is_some());
    let port = port.ok_or_else(odd)?;
    let folder = uri.path().trim_end_matches('/');
    let up = |part: &str| matches!(part.to_ascii_lowercase().replace("%2e", ".").as_str(), "." | "..");
    if folder.contains("//") || folder.split('/').any(up) {
        return Err(odd().into());
    }
    let host = on.host().to_ascii_lowercase();
    match uri.scheme_str() {
        Some("https") => Ok(format!("{SAFE}{host}{}{folder}", if port == ":443" { "" } else { port })),
        Some("http") => Ok(format!("{host}{}{folder}", if port.is_empty() { ":80" } else { port })),
        _ => Err(odd().into()),
    }
}
/// How that's written in a link.
pub(crate) fn link(host: &str, by: PublicKey) -> String {
    let Parts { safe, on, folder } = parts(host);
    if safe { format!("{SAFE}{on}{folder}/#{by}") } else { format!("http://{on}{folder}/?plain#{by}") }
}
/// How that's written down here. An older Ferry on the same data has to be able to read it, and it only knows `http://`. So an
/// HTTPS folder begins with `/.`, which no address somebody types can. That also leaves an older Ferry with no port it can
/// read, so it can't call, and never asks in the open for what should be asked over HTTPS.
pub(crate) fn kept(host: &str, by: PublicKey) -> String {
    let Parts { safe, folder, .. } = parts(host);
    let folder = folder.replace(':', "%3A");
    if safe { format!("http://{}{HIDDEN}{folder}/?plain#{by}", computer(host)) } else { link(host, by) }
}
/// A link to a folder on a web host: `https://HOST/FOLDER/#KEY`, or `http://HOST/FOLDER/?plain#KEY`. HTTPS can only be that,
/// because a ferry has no certificate. Nothing, if it's another kind of link.
pub(crate) fn read(text: &str) -> Option<R<Place>> {
    let (at, by) = text.split_once('#')?;
    let (at, safe) = (at.strip_suffix("?plain").unwrap_or(at), at.starts_with(SAFE));
    if by.starts_with("ferry:") || !(safe || text.contains("?plain#")) {
        return None;
    }
    let place = || {
        let by = PublicKey::read(by).ok_or("That link is missing its key. Copy the whole link they gave you")?;
        let hidden = at.strip_prefix("http://").and_then(|at| at.split_once('/'));
        let hidden = hidden.and_then(|(on, folder)| Some((on, folder.strip_prefix('.')?)));
        let safe = hidden.filter(|(_, folder)| folder.is_empty() || folder.starts_with('/'));
        let at = safe.map_or_else(|| at.to_string(), |(on, folder)| format!("{SAFE}{on}{folder}"));
        Ok(Place { host: address(&at)?, fallback: None, by, lock: 0, plain: true, way: None })
    };
    Some(place())
}

fn trusted() -> R<Arc<ClientConfig>> {
    static ONE: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(made) = ONE.get() {
        return Ok(made.clone());
    }
    let crypto = Arc::new(aws_lc_rs::default_provider());
    let judge = rustls_platform_verifier::Verifier::new(crypto.clone())?;
    let config = ClientConfig::builder_with_provider(crypto)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(judge))
        .with_no_client_auth();
    Ok(ONE.get_or_init(|| Arc::new(config)).clone())
}
/// The line as it is, or HTTPS over it if this device trusts the host's certificate. Nothing has been asked for until it does.
pub(crate) fn open(mut s: Timed, host: &str) -> R<Box<dyn Wire + Send>> {
    if !parts(host).safe {
        return Ok(Box::new(s));
    }
    let on = computer(host);
    let name = on.rsplit_once(':').map_or(on.as_str(), |(name, _)| name).trim_matches(['[', ']']);
    let mut tls = ClientConnection::new(trusted()?, ServerName::try_from(name.to_string())?)?;
    while tls.is_handshaking() {
        tls.complete_io(&mut s).map_err(|e| match e.get_ref().and_then(|e| e.downcast_ref()) {
            Some(rustls::Error::InvalidCertificate(_)) => {
                format!("This device doesn't trust {name}. Its certificate is wrong, or has run out").into()
            }
            _ => Box::<dyn std::error::Error + Send + Sync>::from(e),
        })?;
    }
    Ok(Box::new(StreamOwned::new(tls, s)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;
    use crate::{copy::link as any, line::Line};
    use std::{io::Read, net::TcpListener, thread};

    const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    #[test]
    fn a_folder_on_a_web_host_has_a_link_that_reads_back() {
        for (text, host, computer) in [
            (format!("https://Boats.example/#{KEY}"), "https://boats.example", "boats.example:443"),
            (format!("https://boats.example:443/a/b//#{KEY}"), "https://boats.example/a/b", "boats.example:443"),
            (format!("https://boats.example:8443/a#{KEY}"), "https://boats.example:8443/a", "boats.example:8443"),
            (format!("http://boats.example/a/?plain#{KEY}"), "boats.example:80/a", "boats.example:80"),
            (format!("http://[::1]:9/a%20b/?plain#{KEY}"), "[::1]:9/a%20b", "[::1]:9"),
            (format!("http://boats.example/?plain#{KEY}"), "boats.example:80", "boats.example:80"),
        ] {
            let place = any(&text).unwrap();
            assert_eq!((place.host.as_str(), super::computer(&place.host).as_str()), (host, computer), "{text}");
            assert!(place.plain && place.way.is_none());
            assert_eq!(any(&link(&place.host, place.by)).unwrap(), place);
            assert_eq!(any(&place.link()).unwrap(), place);
        }
        // Without `?plain`, HTTP is still a ferry that has to prove itself.
        assert!(!any(&format!("http://boats.example/#{KEY}")).unwrap().plain);
    }
    /// Somebody can go back to the Ferry they had, or have both. This is how that one read a link, and what it then called.
    #[test]
    fn an_older_ferry_can_read_what_was_written_down_and_never_calls() {
        for at in
            ["https://boats.example", "https://boats.example/a", "https://boats.example:8443/a:80", "https://[::1]/a"]
        {
            let place = any(&format!("{at}/#{KEY}")).unwrap();
            let kept = place.link();
            let (host, key) = kept.strip_prefix("http://").unwrap().split_once('#').unwrap();
            assert!(PublicKey::read(key).is_some());
            let (host, plain) = host.split_once('?').unwrap();
            assert_eq!(plain, "plain");
            let host = host.trim_end_matches('/');
            let (_, port) = host.rsplit_once(':').unwrap();
            assert!(port.parse::<u16>().is_err(), "{host}");
            assert_eq!(super::computer(&any(&kept).unwrap().host), super::computer(&place.host));
            assert!(any(&kept).unwrap().host.starts_with(SAFE));
        }
    }
    #[test]
    fn nothing_odd_gets_into_a_request() {
        for at in [
            "https://a.example/b c",
            "https://a.example/\r\nx: y",
            "https://a.example/../b",
            "https://a.example/%2e%2E/b",
            "https://me:secret@a.example/",
            "https://a.example/b?c=d",
            "https:///b",
            "https://a.example:port/",
            "https://a.example//b",
            "ftp://a.example/",
            "a.example",
            "",
        ] {
            assert!(address(at).is_err(), "{at:?}");
        }
        assert!(address(&format!("https://a.example/{}", "b".repeat(LONGEST))).is_err());
        let thing = Thing::Newest(PublicKey::read(KEY).unwrap());
        assert!(
            ask(thing, "https://a.example/b", 0)
                .starts_with(&format!("GET /b/by/{KEY}.json HTTP/1.1\r\nhost: a.example\r\n"))
        );
        assert_eq!(ask(thing, "a.example:80", 5), http::ask(thing, "a.example:80", 5));
    }
    #[test]
    fn a_host_nobody_vouches_for_hears_nothing() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let place = any(&format!("https://localhost:{}/a/#{KEY}", door.local_addr().unwrap().port())).unwrap();
        let server = thread::spawn(move || {
            let mut line = rustls::ServerConnection::new(crate::tls::server().unwrap()).unwrap();
            let (mut to, mut got) = (door.accept().unwrap().0, vec![]);
            let _ = rustls::Stream::new(&mut line, &mut to).read_to_end(&mut got);
            got
        });
        let by = place.by;
        let e = Line::new(place).get(Thing::Newest(by), 100).unwrap_err();
        assert!(e.to_string().contains("doesn't trust"), "{e}");
        assert!(server.join().unwrap().is_empty());
    }
}
