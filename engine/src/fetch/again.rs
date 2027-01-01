//! What kind of trouble it was, and waiting out the one kind that soon passes by itself.
use super::{Fail, Open, said};
use std::{
    error,
    io::{self, ErrorKind},
    thread,
    time::{Duration, Instant},
};
use ureq::Error;

/// How long a server gets to come back.
const PATIENCE: Duration = Duration::from_secs(3);
/// The first wait. Each one after it is twice as long.
const FIRST: Duration = Duration::from_millis(100);

/// What an app may tell a person about, each with its own way out. Anything else has only its words.
pub fn kind(e: &(dyn error::Error + Send + Sync + 'static)) -> Option<&'static str> {
    match e.downcast_ref()? {
        Fail::Away(_) => Some("unreachable"),
        Fail::Login => Some("login"),
        Fail::Nothing => Some("gone"),
        Fail::Said(_) => None,
    }
}
pub(super) fn away(why: &str) -> Fail {
    Fail::Away(why.into())
}
/// An answer that's no use. From 500 on, the trouble is the server's and may pass.
pub(super) fn trouble(n: u16) -> Fail {
    let why = format!("The server has a problem of its own (it said {n})");
    if n >= 500 { Fail::Away(why) } else { Fail::Said(why) }
}
/// What's wrong with a private line. It's only made once we're talking, so it comes as trouble with the connection.
fn private(e: &io::Error) -> Option<&rustls::Error> {
    e.get_ref()?.downcast_ref()
}
/// In our own words, because the library's can have the address in them.
pub(super) fn why(e: &Error) -> Fail {
    said(match e {
        Error::Other(e) if e.is::<Open>() => {
            "That address isn't on your own network, so anybody on the way could read what you send. Use one that starts with https://"
        }
        Error::HostNotFound => {
            return away("Ferry can't find a computer with that name. Check the address, and that you're online");
        }
        Error::Timeout(_) => return away("The server took too long to answer"),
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
        _ => return away("Ferry can't reach the server. Is it on, and on the same network?"),
    })
}
/// When to stop waiting, for everything one question leads to.
pub(super) fn patience() -> Instant {
    Instant::now() + PATIENCE
}
/// A server that's starting again refuses everybody for a moment. Nothing was sent then, so it's safe to ask once more.
/// Only for reading, and never after it took too long: that was a long wait already.
pub(super) fn patiently<T>(until: Instant, mut ask: impl FnMut() -> Result<T, Error>) -> Result<T, Fail> {
    let mut wait = FIRST;
    loop {
        let e = match ask() {
            Ok(got) => return Ok(got),
            Err(e) => e,
        };
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || !matches!(&e, Error::Io(e) if e.kind() == ErrorKind::ConnectionRefused) {
            return Err(why(&e));
        }
        thread::sleep(wait.min(left));
        wait *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Finder, Line};
    use super::*;
    use std::{
        io::{Read, Write},
        net::{SocketAddr, TcpListener},
        sync::mpsc,
    };
    use ureq::{Agent, config::Config, unversioned::transport::DefaultConnector};

    fn to(at: SocketAddr) -> Line {
        Line::new(&format!("http://{at}/opds"), None).unwrap()
    }
    /// An address where nobody is listening.
    fn nobody() -> SocketAddr {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
    }
    /// Gives everybody the same answer, and says each time somebody came. With no answer, it only listens.
    fn serve(door: TcpListener, answer: Option<&'static str>) -> mpsc::Receiver<()> {
        let (tell, came) = mpsc::channel();
        thread::spawn(move || {
            let mut quiet = vec![];
            for to in door.incoming() {
                let mut to = to.unwrap();
                if tell.send(()).is_err() {
                    return;
                }
                let _ = to.read(&mut [0; 4096]);
                match answer {
                    Some(answer) => drop(to.write_all(answer.as_bytes())),
                    None => quiet.push(to),
                }
            }
        });
        came
    }
    fn called(e: Fail) -> Option<&'static str> {
        kind(&*Box::<dyn error::Error + Send + Sync>::from(e))
    }
    const FINE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi";

    #[test]
    fn a_server_that_is_starting_again_is_waited_for() {
        for progress in [false, true] {
            let at = nobody();
            let late = thread::spawn(move || {
                thread::sleep(Duration::from_millis(150));
                serve(TcpListener::bind(at).unwrap(), Some(FINE))
            });
            let line = to(at);
            let got = if progress { line.progress("/place", None, None) } else { line.page("/opds") };
            assert_eq!(got.unwrap(), b"hi");
            assert_eq!(late.join().unwrap().try_iter().count(), 1);
        }
    }
    #[test]
    fn a_server_that_stays_away_is_given_up_on() {
        let began = Instant::now();
        assert_eq!(called(to(nobody()).page("/opds").unwrap_err()), Some("unreachable"));
        let took = began.elapsed();
        assert!(took >= PATIENCE && took < PATIENCE * 2, "{took:?}");
    }
    #[test]
    fn nothing_is_written_twice() {
        let (line, began) = (to(nobody()), Instant::now());
        assert_eq!(called(line.post("/", "{}").unwrap_err()), Some("unreachable"));
        assert_eq!(called(line.progress("/place", None, Some("{}")).unwrap_err()), Some("unreachable"));
        assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
    }
    #[test]
    fn each_kind_of_trouble_is_told_apart_and_asked_about_once() {
        for (answer, is) in [
            ("HTTP/1.1 500 Oh\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some("unreachable")),
            ("HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some("unreachable")),
            ("HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nhi", Some("unreachable")),
            ("HTTP/1.1 401 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some("login")),
            ("HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some("gone")),
            ("HTTP/1.1 418 Tea\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", None),
        ] {
            let door = TcpListener::bind("127.0.0.1:0").unwrap();
            let line = to(door.local_addr().unwrap());
            let came = serve(door, Some(answer));
            assert_eq!(called(line.page("/opds").unwrap_err()), is, "{answer}");
            assert_eq!(came.try_iter().count(), 1, "{answer}");
        }
    }
    #[test]
    fn a_server_that_never_answers_is_asked_once() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut line = to(door.local_addr().unwrap());
        let short = Config::builder().timeout_recv_response(Some(Duration::from_millis(200))).build();
        line.agent = Agent::with_parts(short, DefaultConnector::default(), Finder::default());
        let came = serve(door, None);
        assert_eq!(called(line.page("/opds").unwrap_err()), Some("unreachable"));
        assert_eq!(came.try_iter().count(), 1);
    }
}
