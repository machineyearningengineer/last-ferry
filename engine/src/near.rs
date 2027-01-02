//! Finding a device of yours again after its address changed. Routers hand out new ones now and then, and nobody should have
//! to type one in twice. Nothing is announced on the network. The places it could be are tried, and only the device that
//! proves it's yours is believed.
use crate::{
    R,
    answers::{my_address, now},
    everywhere,
    ours::{Device, Ours},
    owner::PORT,
    shelf::Shelf,
};
use ferry_typed::DOORS;
use std::{
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    sync::Mutex,
    thread,
    time::Duration,
};

/// How many places are tried at once, and how long each gets. Everybody here is one hop away.
const AT_ONCE: usize = 32;
const BRIEF: Duration = Duration::from_millis(600);
/// How many that picked up are asked to prove who they are.
const MOST: usize = 8;
/// How long to wait before looking through the same network again. It doubles, up to an hour.
const FIRST: u64 = 10 * 60;
const LONGEST: u64 = 60 * 60;

/// Where one of your devices can be asked, if it ever said.
pub(crate) fn link(shelf: &Shelf, key: &str) -> R<Option<String>> {
    shelf.said_of(key.as_bytes(), "ferry")?.map(|said| known(shelf, key, &said)).transpose()
}
/// Where a device is now: where it says, unless it was found somewhere else since it said so.
pub(crate) fn known(shelf: &Shelf, key: &str, said: &str) -> R<String> {
    let found = shelf.own(&format!("near {key}"))?;
    let found = found.as_deref().and_then(|both| both.split_once(' ')).filter(|(was, _)| *was == said);
    Ok(found.map_or(said, |(_, now)| now).to_string())
}
/// Looks for a device that isn't where it said, and swaps with it if it's found. Says where that is, and how much was new.
pub(crate) fn look(shelf: &Shelf, ours: &Ours, key: &str, said: &str) -> R<Option<(String, usize)>> {
    let Some(me) = my_address().and_then(|me| me.parse::<Ipv4Addr>().ok()) else { return Ok(None) };
    let places = places(said, me);
    // Only a private network is gone through, and that can be a café's too. One you pay for isn't.
    if places.is_empty() || everywhere::metered() {
        return Ok(None);
    }
    let [a, b, c, _] = me.octets();
    let (name, net, now) = (format!("sought {key}"), format!("{a}.{b}.{c}"), now());
    let last = shelf.own(&name)?.unwrap_or_default();
    let last = match last.split(' ').collect::<Vec<_>>()[..] {
        [was, until, wait] if was == net => until.parse::<u64>().ok().zip(wait.parse::<u64>().ok()),
        _ => None,
    };
    let wait = match last {
        Some((until, _)) if now < until => return Ok(None),
        Some((_, wait)) => u64::min(wait * 2, LONGEST),
        None => FIRST,
    };
    shelf.set(&name, &format!("{net} {} {wait}", now + wait))?;
    let found = among(shelf, ours, said, &places)?;
    if let Some((at, _)) = &found {
        shelf.set(&format!("near {key}"), &format!("{said} {at}"))?;
        shelf.unset(&name)?;
    }
    Ok(found)
}
/// Where it could be: behind another of Ferry's usual ports, or at its own port anywhere on this network. Nowhere, if it was
/// never on a home network, or uses a port of its own.
fn places(said: &str, me: Ipv4Addr) -> Vec<SocketAddrV4> {
    let usual = PORT..PORT + u16::from(DOORS);
    let host = said.strip_prefix("http://").and_then(|rest| rest.split('/').next());
    let Some(was) = host.and_then(|host| host.parse::<SocketAddrV4>().ok()) else { return vec![] };
    if !was.ip().is_private() || !me.is_private() || !usual.contains(&was.port()) {
        return vec![];
    }
    let [a, b, c, _] = me.octets();
    let same = usual.map(|port| SocketAddrV4::new(*was.ip(), port));
    let around = (1..255).map(|last| SocketAddrV4::new(Ipv4Addr::new(a, b, c, last), was.port()));
    same.chain(around.filter(|at| *at.ip() != me && at.ip() != was.ip())).filter(|at| *at != was).collect()
}
/// The one that's yours, among these. Whoever isn't learns nothing, because nothing is said before they've proved it.
fn among(shelf: &Shelf, ours: &Ours, said: &str, places: &[SocketAddrV4]) -> R<Option<(String, usize)>> {
    let Some((_, by)) = said.split_once('#') else { return Ok(None) };
    let (next, open) = (Mutex::new(places.iter()), Mutex::new(vec![]));
    thread::scope(|s| {
        for _ in 0..AT_ONCE.min(places.len()) {
            s.spawn(|| {
                while let Some(at) = next.lock().ok().and_then(|mut next| next.next()) {
                    if TcpStream::connect_timeout(&(*at).into(), BRIEF).is_ok()
                        && let Ok(mut open) = open.lock()
                    {
                        open.push(*at);
                    }
                }
            });
        }
    });
    for at in open.into_inner().unwrap_or_default().into_iter().take(MOST) {
        let at = format!("http://{at}/#{by}");
        if let Ok(heard) = ours.swap(shelf, &mut Device::at(&at, ours)?) {
            return Ok(Some((at, heard)));
        }
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        disk,
        entry::tests::Home,
        ours,
        owner::{self, Pass},
        share, tls,
    };
    use std::net::TcpListener;

    #[test]
    fn only_a_home_network_is_looked_through() {
        let me = Ipv4Addr::new(192, 168, 1, 9);
        let at = |said: &str| places(&format!("http://{said}/#key"), me);
        let all = at(&format!("192.168.1.4:{PORT}"));
        assert!(all.contains(&SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 77), PORT)));
        assert!(all.contains(&SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 4), PORT + 1)));
        let (own, old) = (SocketAddrV4::new(me, PORT), SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 4), PORT));
        assert!(!all.contains(&own) && !all.contains(&old));
        assert!(at("192.168.1.4:50000").is_empty(), "a port somebody chose");
        assert!(at(&format!("8.8.8.8:{PORT}")).is_empty(), "somewhere on the internet");
        assert!(at("desk.example:7077").is_empty(), "a name finds its own way");
        let out = places(&format!("http://192.168.1.4:{PORT}/#key"), Ipv4Addr::new(8, 8, 4, 4));
        assert!(out.is_empty(), "not at home");
    }
    /// A ferry on this computer that's up, and where.
    pub(crate) fn up(name: &str, secret: &[u8], works: &[&str]) -> (Home, SocketAddrV4, String) {
        let home = Home::new(name);
        works.iter().zip(1..).for_each(|(work, n)| home.put(work, n));
        home.ask("look", serde_json::json!({})).unwrap();
        let (at, folder) = (home.0.join("home"), home.0.join("comics").canonicalize().unwrap());
        ours::join(&at, secret).unwrap();
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, key) = (door.local_addr().unwrap().port(), disk::key(&at).unwrap());
        let name = key.public().to_string();
        let pass = Pass { secret: owner::fresh().unwrap(), app: false, out: None };
        let (shelf, private) = (Shelf::open(&at, &folder).unwrap(), tls::server().unwrap());
        thread::spawn(move || share::run(shelf, at, key, private, door, pass));
        (home, SocketAddrV4::new(Ipv4Addr::LOCALHOST, port), name)
    }
    #[test]
    fn only_the_device_that_proves_it_is_yours_is_found() {
        let secret = [7; 32];
        let (_desk, right, key) = up("near-desk", &secret, &["One"]);
        let (_other, wrong, _) = up("near-other", &[8; 32], &["One"]);
        let phone = Home::new("near-phone");
        let (at, folder) = (phone.0.join("home"), phone.0.join("comics").canonicalize().unwrap());
        let (ours, shelf) = (ours::join(&at, &secret).unwrap(), Shelf::open(&at, &folder).unwrap());
        // Something that picks up and says nothing Ferry understands.
        let odd = TcpListener::bind("127.0.0.1:0").unwrap();
        let odd_at = SocketAddrV4::new(Ipv4Addr::LOCALHOST, odd.local_addr().unwrap().port());
        thread::spawn(move || odd.incoming().for_each(drop));
        let said = format!("http://192.168.77.77:{PORT}/#{key}");
        let found = among(&shelf, &ours, &said, &[odd_at, wrong, right]).unwrap();
        assert_eq!(found.map(|(at, _)| at), Some(format!("http://{right}/#{key}")));
        assert!(among(&shelf, &ours, &said, &[odd_at, wrong]).unwrap().is_none());
        // Kept for as long as the device says it's where it was.
        shelf.set("near a", &format!("{said} elsewhere")).unwrap();
        assert_eq!(known(&shelf, "a", &said).unwrap(), "elsewhere");
        assert_eq!(known(&shelf, "a", "moved").unwrap(), "moved");
    }
}
