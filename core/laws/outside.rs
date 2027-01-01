//! What a router or a helper may say, and what's made of it. Everything here comes from another machine.
use ferry_integrations::outside::{
    BACK, Frame, MapReply, SIZE, WAY_LASTS, address, ask_address, ask_way, back, map_reply, on_the_internet, place_of,
    search,
};
use std::net::Ipv4Addr;

const ROUTER: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 1);

#[test]
fn a_frame_comes_back_as_it_went() {
    let some = [7; 32];
    for frame in [
        Frame::Join(some),
        Frame::Here,
        Frame::Open(1),
        Frame::Open(65535),
        Frame::Full,
        Frame::Ring(some, [9; 16]),
        Frame::Still,
    ] {
        assert_eq!(Frame::read(&frame.write()), Some(frame));
    }
}

#[test]
fn a_frame_says_one_thing_or_nothing() {
    // Everything after what it says is empty, so nothing can be hidden there and a later version can't be half understood.
    for frame in
        [Frame::Join([7; 32]), Frame::Here, Frame::Open(9), Frame::Full, Frame::Ring([7; 32], [9; 16]), Frame::Still]
    {
        let good = frame.write();
        let mut odd = good;
        odd[SIZE - 1] = 1;
        assert_eq!(Frame::read(&odd), None);
        assert_eq!(Frame::read(&good[..SIZE - 1]), None);
        assert_eq!(Frame::read(&[&good[..], &[0]].concat()), None);
    }
    for kind in 0..=255 {
        let mut raw = [0; SIZE];
        raw[0] = kind;
        // Nobody can come in at no port.
        assert_eq!(Frame::read(&raw).is_some(), matches!(kind, 1 | 2 | 4 | 5 | 6), "{kind}");
    }
}

#[test]
fn calling_back_needs_the_whole_ticket() {
    let raw = back([5; 32]);
    assert_eq!(address_of_ticket(&raw), Some([5; 32]));
    assert_eq!(address_of_ticket(&raw[1..]), None);
    assert_eq!(address_of_ticket(&raw[..raw.len() - 1]), None);
    // A private line starts with 22, so neither can be taken for the other.
    assert_ne!(BACK[0], 22);
}
fn address_of_ticket(raw: &[u8]) -> Option<[u8; 32]> {
    ferry_integrations::outside::ticket(raw)
}

#[test]
fn only_an_address_everybody_can_reach_counts() {
    for near in [
        "0.0.0.0",
        "10.1.2.3",
        "100.64.0.1",
        "100.127.255.255",
        "127.0.0.1",
        "169.254.1.1",
        "172.16.0.1",
        "172.31.9.9",
        "192.168.0.4",
        "192.0.0.8",
        "224.0.0.1",
        "240.0.0.1",
        "255.255.255.255",
    ] {
        assert!(!on_the_internet(near.parse().unwrap()), "{near}");
    }
    for far in ["8.8.8.8", "100.63.255.255", "100.128.0.1", "172.15.0.1", "172.32.0.1", "192.0.1.1", "223.255.255.255"]
    {
        assert!(on_the_internet(far.parse().unwrap()), "{far}");
    }
}

#[test]
fn a_router_is_asked_in_the_form_it_knows() {
    // RFC 6886, 3.2 and 3.3.
    assert_eq!(ask_address(), [0, 0]);
    assert_eq!(ask_way(0x1234, 0x5678, WAY_LASTS), [0, 2, 0, 0, 0x12, 0x34, 0x56, 0x78, 0, 0, 0x0e, 0x10]);
}

#[test]
fn a_router_answers_only_what_was_asked() {
    let here = [0, 128, 0, 0, 0, 0, 0, 1, 203, 0, 113, 9];
    assert_eq!(address(&here), Some(Ipv4Addr::new(203, 0, 113, 9)));
    let way = [0, 130, 0, 0, 0, 0, 0, 1, 0x12, 0x34, 0x56, 0x79, 0, 0, 0x0e, 0x10];
    // It may choose another port outside, never another one inside.
    assert_eq!(map_reply(&way, 0x1234), Some(MapReply::Open { port: 0x5679, seconds: 3600 }));
    assert_eq!(map_reply(&way, 0x1235), None);
    let (mut no, mut none, mut ended) = (way, way, way);
    no[3] = 2;
    assert_eq!(map_reply(&no, 0x1234), Some(MapReply::Refused(2)));
    none[10..12].fill(0);
    assert_eq!(map_reply(&none, 0x1234), None, "a way in at no port");
    ended[12..].fill(0);
    assert_eq!(map_reply(&ended, 0x1234), None, "a way in that has ended");
    for cut in 0..way.len() {
        assert_eq!(map_reply(&way[..cut], 0x1234), None);
        assert_eq!(address(&here[..cut.min(11)]), None);
    }
    for at in 0..2 {
        let (mut a, mut b) = (here, way);
        a[at] ^= 1;
        b[at] ^= 1;
        assert_eq!((address(&a), map_reply(&b, 0x1234)), (None, None));
    }
}

#[test]
fn a_router_can_only_send_us_to_itself() {
    let say = |at: &str| format!("HTTP/1.1 200 OK\r\nST: x\r\nLocation: {at}\r\n\r\n").into_bytes();
    let good = say("http://192.168.1.1:5000/root.xml");
    assert_eq!(place_of(&good, ROUTER), Some("http://192.168.1.1:5000/root.xml"));
    assert_eq!(place_of(&say("http://192.168.1.1/x"), ROUTER), Some("http://192.168.1.1/x"));
    // Somebody else on the network answered, or it points at something else there, or at the internet.
    assert_eq!(place_of(&good, Ipv4Addr::new(192, 168, 1, 2)), None);
    for odd in [
        "http://192.168.1.2:5000/root.xml",
        "https://192.168.1.1/x",
        "http://router.local/x",
        "http://192.168.1.1@evil.example/x",
        "http://192.168.1.1:5000@evil.example/x",
        "http://192.168.1.1:0/x",
        "http://192.168.1.1:99999/x",
        "http://192.168.1.1",
        "",
        "http://192.168.1.1/a b",
        "http://192.168.1.10/x",
        "file:///etc/passwd",
        "http://192.168.1.1:+80/x",
    ] {
        assert_eq!(place_of(&say(odd), ROUTER), None, "{odd}");
    }
    // A router is at home. One that answers from the internet isn't ours.
    let far = Ipv4Addr::new(8, 8, 8, 8);
    assert_eq!(place_of(&say("http://8.8.8.8/x"), far), None);
    assert_eq!(place_of(b"NOTIFY * HTTP/1.1\r\nLocation: http://192.168.1.1/x\r\n\r\n", ROUTER), None);
    assert_eq!(place_of(&[0xff; 64], ROUTER), None);
    assert!(search().starts_with("M-SEARCH * HTTP/1.1\r\n") && search().ends_with("\r\n\r\n"));
}
