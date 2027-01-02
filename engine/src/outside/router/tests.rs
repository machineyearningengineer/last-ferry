//! A router made up here, on this computer's own address, that can be as unhelpful as the real ones.
use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
};

const ME: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// Answers each packet with whatever `say` makes of it.
fn udp(say: impl Fn(&[u8]) -> Vec<Vec<u8>> + Send + 'static) -> SocketAddrV4 {
    let s = UdpSocket::bind((ME, 0)).unwrap();
    let SocketAddr::V4(at) = s.local_addr().unwrap() else { panic!() };
    thread::spawn(move || {
        let mut b = [0; 2048];
        while let Ok((n, from)) = s.recv_from(&mut b) {
            say(&b[..n]).iter().for_each(|said| drop(s.send_to(said, from)));
        }
    });
    at
}
/// Answers each request with a status and a body, and remembers what was asked.
fn web(say: impl Fn(&str) -> (u16, String) + Send + 'static) -> (u16, Arc<Mutex<Vec<String>>>) {
    let (door, asked) = (TcpListener::bind((ME, 0)).unwrap(), Arc::<Mutex<Vec<String>>>::default());
    let (port, seen) = (door.local_addr().unwrap().port(), asked.clone());
    thread::spawn(move || {
        for s in door.incoming() {
            let (mut s, mut got, mut b) = (s.unwrap(), String::new(), [0; 4096]);
            s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
            while let Ok(n @ 1..) = s.read(&mut b) {
                got += &String::from_utf8_lossy(&b[..n]);
                if got.ends_with("</s:Envelope>") || got.starts_with("GET") && got.ends_with("\r\n\r\n") {
                    break;
                }
            }
            let (status, body) = say(&got);
            seen.lock().unwrap().push(got);
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = s.write_all((head + &body).as_bytes());
        }
    });
    (port, asked)
}
fn found(port: u16) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nLOCATION: http://127.0.0.1:{port}/root.xml\r\n\r\n").into_bytes()
}
fn about(control: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><serviceList><service>\
         <serviceType>{}</serviceType><controlURL>{control}</controlURL></service></serviceList></device></root>",
        SERVICES[0]
    )
}
fn address_is(ip: &str) -> String {
    format!("<e><b><r><NewExternalIPAddress>{ip}</NewExternalIPAddress></r></b></e>")
}
fn no(code: u32) -> (u16, String) {
    (500, format!("<e><f><errorCode>{code}</errorCode></f></e>"))
}
/// A whole UPnP router, and what it was asked.
fn upnp(ip: &'static str, add: impl Fn(&str) -> (u16, String) + Send + 'static) -> (Router, Arc<Mutex<Vec<String>>>) {
    let (port, asked) = web(move |got| {
        if got.starts_with("GET /root.xml") {
            (200, about("/ctl"))
        } else if got.contains("GetExternalIPAddress") {
            (200, address_is(ip))
        } else {
            add(got)
        }
    });
    (Router { me: ME, pmp: vec![], upnp: vec![udp(move |_| vec![found(port)])] }, asked)
}
fn pmp_router(ip: [u8; 4], map: impl Fn(&[u8]) -> Vec<u8> + Send + 'static) -> Router {
    let at =
        udp(move |got| vec![if got.len() == 2 { [&[0, 128, 0, 0, 0, 0, 0, 1][..], &ip].concat() } else { map(got) }]);
    Router { me: ME, pmp: vec![at], upnp: vec![] }
}
fn yes(got: &[u8], port: u16) -> Vec<u8> {
    [&[0, 130, 0, 0, 0, 0, 0, 1][..], &got[4..6], &port.to_be_bytes(), &[0, 0, 14, 16]].concat()
}

#[test]
fn a_router_that_knows_nat_pmp_opens_a_way() {
    let way = pmp_router([203, 0, 113, 9], |got| yes(got, 4001)).open(4000, 4000).unwrap();
    assert_eq!(way.at(), "203.0.113.9:4001");
    let no = pmp_router([203, 0, 113, 9], |got| {
        let mut said = yes(got, 4001);
        said[3] = 2;
        said
    });
    assert_eq!(no.open(4000, 4000).unwrap_err(), Now::Shut);
}
#[test]
fn a_router_behind_another_one_is_said_to_be() {
    for ip in [[192, 168, 0, 2], [100, 64, 3, 4], [10, 0, 0, 1]] {
        assert_eq!(pmp_router(ip, |got| yes(got, 4001)).open(4000, 4000).unwrap_err(), Now::Second);
    }
    let (router, asked) = upnp("100.64.3.4", |_| (200, "<e/>".into()));
    assert_eq!(router.open(4000, 4000).unwrap_err(), Now::Second);
    assert!(!asked.lock().unwrap().iter().any(|got| got.contains("AddPortMapping")), "it opened a way to nowhere");
}
#[test]
fn a_router_that_knows_upnp_opens_a_way_and_closes_it() {
    let (router, asked) = upnp("203.0.113.9", |_| (200, "<e/>".into()));
    let way = router.open(4000, 4001).unwrap();
    assert_eq!(way.at(), "203.0.113.9:4001");
    way.close();
    let asked = asked.lock().unwrap();
    let add = asked.iter().find(|got| got.contains("#AddPortMapping")).unwrap();
    for part in
        ["<NewInternalPort>4000<", "<NewExternalPort>4001<", "<NewInternalClient>127.0.0.1<", "<NewLeaseDuration>3600<"]
    {
        assert!(add.contains(part), "{part}");
    }
    assert!(asked.last().unwrap().contains("#DeletePortMapping"));
}
#[test]
fn a_taken_port_or_an_old_router_is_worked_around() {
    let (router, _) =
        upnp("203.0.113.9", |got| if got.contains("Port>4001<") { no(718) } else { (200, "<e/>".into()) });
    assert!((20_000..60_000).contains(&router.open(4000, 4001).unwrap().port));
    let (router, _) =
        upnp("203.0.113.9", |got| if got.contains("Duration>0<") { (200, "<e/>".into()) } else { no(725) });
    assert_eq!(router.open(4000, 4001).unwrap().port, 4001);
    // One that always says no is only asked a few times.
    for code in [718, 725, 606] {
        let (router, asked) = upnp("203.0.113.9", move |_| no(code));
        assert_eq!(router.open(4000, 4001).unwrap_err(), Now::Shut);
        assert!(asked.lock().unwrap().len() <= 2 + PORTS);
    }
}
#[test]
fn something_pretending_to_be_a_router_gets_nowhere_and_soon() {
    let began = Instant::now();
    // It sends us to somebody else, for what it is or for what to ask.
    let (other, asked) = web(|_| (200, address_is("203.0.113.9")));
    let (port, _) = web(move |_| (200, about(&format!("http://127.0.0.2:{other}/ctl"))));
    let elsewhere = Router { me: ME, pmp: vec![], upnp: vec![udp(move |_| vec![found(port)])] };
    assert_eq!(elsewhere.open(4000, 4000).unwrap_err(), Now::Shut);
    let moved =
        udp(move |_| vec![format!("HTTP/1.1 200 OK\r\nLOCATION: http://127.0.0.2:{other}/\r\n\r\n").into_bytes()]);
    assert_eq!(Router { me: ME, pmp: vec![], upnp: vec![moved] }.open(4000, 4000).unwrap_err(), Now::Shut);
    assert!(asked.lock().unwrap().is_empty());
    // It says far too much, or nonsense, or a great many things.
    let big = format!("<root>{}</root>", "a".repeat(PAGE as usize + 1));
    for page in [big, "<root".into(), "<!DOCTYPE a [<!ENTITY b \"c\">]><root>&b;</root>".into(), String::new()] {
        let (port, _) = web(move |_| (200, page.clone()));
        let many = udp(move |_| (0..200).map(|_| found(port)).collect());
        assert_eq!(Router { me: ME, pmp: vec![], upnp: vec![many] }.open(4000, 4000).unwrap_err(), Now::Shut);
    }
    let noise = udp(|_| vec![vec![0xff; 1500], vec![], b"HTTP/1.1 200 OK\r\nLOCATION: \r\n\r\n".to_vec()]);
    assert_eq!(Router { me: ME, pmp: vec![noise], upnp: vec![noise] }.open(4000, 4000).unwrap_err(), Now::Shut);
    assert!(began.elapsed() < Duration::from_secs(30), "{:?}", began.elapsed());
}
#[test]
fn a_router_that_never_finishes_is_given_up_on() {
    let door = TcpListener::bind((ME, 0)).unwrap();
    let port = door.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in door.incoming() {
            thread::spawn(move || {
                let mut s = s.unwrap();
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n");
                while s.write_all(b" ").is_ok() {
                    thread::sleep(Duration::from_millis(100));
                }
            });
        }
    });
    let began = Instant::now();
    let slow = Router { me: ME, pmp: vec![], upnp: vec![udp(move |_| vec![found(port)])] };
    assert_eq!(slow.open(4000, 4000).unwrap_err(), Now::Shut);
    assert!(began.elapsed() < LISTEN + PATIENCE * 2, "{:?}", began.elapsed());
}
