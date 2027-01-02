use super::{
    places::{GONE, change},
    *,
};
use crate::{answers::now, line::dial, tls::call};
use std::{fs, path::Path};

fn home(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("ferry-helper-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    disk::make(&at).unwrap();
    at
}
/// A home that says whatever it's told to. It's given what the helper said back.
fn joins(to: &Place, secret: [u8; 32]) -> R<(Box<dyn Wire + Send>, Frame)> {
    let (mut s, line) = call(Timed::new(dial(&to.host)?, SOON)?)?;
    s.write_all(to.way.as_ref().unwrap().prove(to.by, line)?.as_bytes())?;
    let mut size = [0; 2];
    s.read_exact(&mut size)?;
    let mut raw = vec![0; u16::from_be_bytes(size).into()];
    s.read_exact(&mut raw)?;
    tls::proved(&raw, line, to)?;
    s.write_all(&Frame::Join(secret).write())?;
    let said = hear(&mut s, SOON)?;
    Ok((Box::new(s), said))
}
fn starts(at: &Path, homes: u16) -> Place {
    let (key, secret) = (disk::key(at).unwrap(), secret(at, false).unwrap());
    let name = key.public();
    let port = (0..20).find_map(|_| {
        let first = 20_000 + u16::from_be_bytes(random().unwrap()[..2].try_into().unwrap()) % 30_000;
        let free = (first..=first + homes).all(|p| std::net::TcpListener::bind(("0.0.0.0", p)).is_ok());
        free.then(|| run(at.into(), disk::key(at).unwrap(), secret, first, homes).ok())?
    });
    read(&format!("ferry://127.0.0.1:{}/?help={secret}#{name}", port.unwrap())).unwrap()
}

#[test]
fn a_helpers_link_is_exactly_that() {
    let at = home("link");
    let key = disk::key(&at).unwrap().public();
    let secret = "ab".repeat(32);
    let good = format!("ferry://203.0.113.5:7070/?help={secret}#{key}");
    assert_eq!(read(&good).unwrap().host, "203.0.113.5:7070");
    for odd in [
        good.replace("help", "invite"),
        good.replace("ferry://", "http://"),
        good.replace(":7070", ""),
        good.replace(":7070", ":0"),
        good.replace("203.0.113.5", "helper.example"),
        good.replace('#', "&x=1#"),
        good.replace("ab#", "#"),
        format!("{good}x"),
        String::new(),
    ] {
        assert!(read(&odd).is_err(), "{odd}");
    }
    let _ = fs::remove_dir_all(at);
}
#[test]
fn each_home_keeps_its_own_port_and_there_are_only_so_many() {
    let at = home("ports");
    let who = |n: u8| Print::of(&[n]);
    let port = |n| port_for(&at, who(n), 7000, 2).unwrap();
    assert_eq!([port(1), port(2), port(1), port(3)], [Some(7001), Some(7002), Some(7001), None]);
    // Somebody who's been gone for months makes room, and the secret in the link stays.
    let kept = secret(&at, false).unwrap();
    change(&at, |all| {
        all.iter_mut().filter(|row| row["port"] == 7001).for_each(|row| row["seen"] = json!(now() - GONE - 1));
        Ok(())
    })
    .unwrap();
    assert_eq!([port(3), port(1)], [Some(7001), None]);
    assert_eq!(secret(&at, false).unwrap(), kept);
    assert_ne!(secret(&at, true).unwrap(), kept);
    assert_eq!(port(3), Some(7001));
    let _ = fs::remove_dir_all(at);
}
#[test]
fn only_somebody_with_the_link_gets_a_place() {
    let at = home("place");
    let to = starts(&at, 2);
    let (mut first, said) = joins(&to, [1; 32]).unwrap();
    let Frame::Open(port) = said else { panic!("{said:?}") };
    // Somebody else's secret, and no proof at all.
    let mut wrong = to.clone();
    wrong.way = Some(Way::from_link(Caller::Guest, Print::of(b"guess")));
    assert!(joins(&wrong, [2; 32]).is_err());
    for junk in [&b"GET / HTTP/1.1\r\n\r\n"[..], b"ferry calls back", &back([0; 32])] {
        let mut s = dial(&to.host).unwrap();
        s.write_all(junk).unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        let mut said = vec![];
        let _ = s.read_to_end(&mut said);
        assert!(said.is_empty(), "a stranger was told {said:?}");
    }
    let (_second, said) = joins(&to, [2; 32]).unwrap();
    assert!(matches!(said, Frame::Open(other) if other != port));
    assert_eq!(joins(&to, [3; 32]).unwrap().1, Frame::Full);

    // A ticket opens one call, once.
    let mut guest = dial(&format!("127.0.0.1:{port}")).unwrap();
    let Frame::Ring(ticket, who) = hear(&mut *first, SOON).unwrap() else { panic!() };
    assert_ne!(who, [0; 16]);
    let bring = |ticket| {
        let mut s = dial(&to.host).unwrap();
        s.write_all(&back(ticket)).unwrap();
        s.set_read_timeout(Some(SOON)).unwrap();
        s
    };
    let mut ours = bring(ticket);
    guest.write_all(b"hello").unwrap();
    let mut got = [0; 5];
    ours.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"hello");
    assert!(matches!(bring(ticket).read(&mut got), Ok(0) | Err(_)), "the same ticket worked twice");
    // Finishing one way leaves the other open.
    guest.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(ours.read(&mut got).unwrap(), 0);
    ours.write_all(b"there").unwrap();
    guest.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"there");

    // The same home on a new line takes its port with it. Once it's gone, whoever calls hears so straight away.
    let (again, said) = joins(&to, [1; 32]).unwrap();
    assert_eq!(said, Frame::Open(port));
    let _ = fs::remove_dir_all(at);
    drop(again);
}
#[test]
fn one_address_cant_take_every_place() {
    let count = Arc::<Count>::default();
    let [a, b] = [1, 2].map(|n| IpAddr::from([10, 0, 0, n]));
    let held: Vec<_> = std::iter::from_fn(|| count.one(a, 5, 3)).collect();
    assert_eq!(held.len(), 3);
    let more: Vec<_> = std::iter::from_fn(|| count.one(b, 5, 3)).collect();
    assert_eq!(more.len(), 2);
    drop(held);
    assert!(count.one(a, 5, 3).is_some());
    drop(more);
    assert!(lock(&count.each).is_empty());
}
