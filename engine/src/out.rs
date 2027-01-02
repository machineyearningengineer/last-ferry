//! An app's door to your own network, so your other devices can find this one. It opens when you add a device,
//! join one or invite somebody, and again at each start while you have any. Whoever comes in here still has to show who they are.
use crate::{
    R,
    answers::{my_address, now},
    apps, community, devices, disk, everywhere, invite, ours,
    owner::{self, PORT, Pass},
    share,
    shelf::Shelf,
    tls,
};
use ferry_typed::DOORS;
use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
use std::{
    fmt::Write,
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// A door that's open to the network, and what shuts it.
struct Open {
    port: u16,
    on: Arc<AtomicBool>,
}
/// The one door an open folder has, if it has one.
#[derive(Default)]
pub(crate) struct Out(Mutex<Option<Open>>);

/// Fetches what has been listed, beside everything else.
pub(crate) type Carry = Box<dyn Fn() + Send>;

/// How often it's asked whether anybody still needs the door.
const OFTEN: Duration = Duration::from_secs(60);
/// A door lets everybody go, once its app has opened another folder.
impl Drop for Out {
    fn drop(&mut self) {
        if let Some(open) = self.0.get_mut().unwrap_or_else(PoisonError::into_inner).take() {
            open.shut();
        }
    }
}
/// Whether anything on this computer is at that port.
fn taken(port: u16) -> bool {
    TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(200)).is_ok()
}
impl Open {
    fn answers(&self) -> bool {
        taken(self.port)
    }
    /// It's waiting for somebody, so somebody has to knock before it notices.
    fn shut(&self) {
        self.on.store(false, Ordering::Release);
        self.answers();
    }
}
/// Where others can reach this port, if this device is on a network at all.
fn place(home: &Path, port: u16) -> R<String> {
    let me = my_address().ok_or("Connect to Wi-Fi first, so your devices can find each other")?;
    Ok(format!("http://{me}:{port}/#{}", disk::key(home)?.public()))
}
/// Whether another device of yours may come looking for this one.
fn needed(shelf: &Shelf, home: &Path) -> R<bool> {
    Ok(ours::ours(home)?.is_some() && shelf.devices()?.len() > 1
        || devices::waiting(shelf, home)?.is_some()
        || invite::any(shelf, home)?
        || community::hosting(home)?
        || apps::any(shelf, home)?)
}
/// Opens the door if there's a reason to. Nothing happens if it's open already, or another Ferry here is sharing the folder.
pub(crate) fn again(out: &Arc<Out>, folder: &Path, home: &Path, carry: Carry) -> R<()> {
    if needed(&Shelf::open(home, folder)?, home)? { open(out, folder, home, carry) } else { Ok(()) }
}
/// Shuts it, so the next one is opened with the key you have now.
pub(crate) fn close(out: &Out, shelf: &Shelf) -> R<()> {
    if let Some(open) = out.0.lock().unwrap_or_else(PoisonError::into_inner).take() {
        open.shut();
        shelf.set("door", "")?;
    }
    Ok(())
}
/// Opens the door, and keeps swapping with your other devices until nobody needs it.
pub(crate) fn open(out: &Arc<Out>, folder: &Path, home: &Path, carry: Carry) -> R<()> {
    disk::sharing(home)?;
    let mut held = out.0.lock().unwrap_or_else(PoisonError::into_inner);
    let shelf = Shelf::open(home, folder)?;
    if let Some(open) = held.as_ref().filter(|open| open.answers()) {
        // This device may be on another network by now, or a `ferry share` that's only for this computer said there's no door.
        shelf.set("door", &place(home, open.port)?)?;
        everywhere::nudge();
        return Ok(());
    }
    // A phone takes the door away while an app sleeps. Whoever kept that one has to stop, or two would say where we are.
    if let Some(old) = held.take() {
        old.shut();
    }
    if devices::door(&shelf)?.is_some() {
        return Ok(());
    }
    // The usual place, so a device that's away finds this one where it was. The next few are places a
    // typed code can lead to. Anywhere will do if they're taken. A Ferry that's only for this
    // computer can have a port that still looks free from outside.
    let door = (PORT..PORT + u16::from(DOORS))
        .filter(|port| !taken(*port))
        .find_map(|port| TcpListener::bind(("0.0.0.0", port)).ok())
        .map_or_else(|| TcpListener::bind(("0.0.0.0", 0)), Ok)?;
    let port = door.local_addr()?.port();
    let (key, private, on) = (disk::key(home)?, tls::server()?, Arc::new(AtomicBool::new(true)));
    shelf.set("door", &place(home, port)?)?;
    shelf.set("opened", &now().to_string())?;
    let pass = Pass { secret: owner::fresh()?, app: true, out: Some(on.clone()) };
    let (mine, at) = (shelf.again(home)?, home.to_path_buf());
    thread::spawn(move || share::run(mine, at, key, private, door, pass));
    *held = Some(Open { port, on: on.clone() });
    let (out, home) = (Arc::downgrade(out), home.to_path_buf());
    thread::spawn(move || keep(&shelf, &home, port, &on, &out, &carry));
    Ok(())
}
fn keep(shelf: &Shelf, home: &Path, port: u16, on: &AtomicBool, out: &Weak<Out>, carry: &Carry) {
    let (mut seen, mut wanted) = (0, Instant::now());
    let done = loop {
        let Some(out) = out.upgrade().filter(|_| on.load(Ordering::Acquire)) else { break false };
        let yes = needed(shelf, home).unwrap_or(true);
        // It opens just before there's a code or an invitation, so it stays a while without one.
        if yes || wanted.elapsed() < OFTEN {
            drop(out); // another folder may be opened meanwhile, and then this door shuts
            if yes {
                wanted = Instant::now();
                if let Err(e) = devices::once(shelf, home, place(home, port).ok()) {
                    eprintln!("ferry: {e}");
                }
            }
            if everywhere::rest(&mut seen, OFTEN) {
                carry();
            }
            continue;
        }
        if let Some(open) = out.0.lock().unwrap_or_else(PoisonError::into_inner).take_if(|open| open.port == port) {
            open.shut();
        }
        break true;
    };
    // Nobody should be sent to a door that's shut. Another may be open by now, and that one stays.
    if done || matches!(devices::door(shelf), Ok(None)) {
        let _ = shelf.set("door", "");
    }
}

/// How many squares a pairing code has along each side, with the empty edge that cameras look for. It's always the same,
/// so a screen can be drawn for it.
const SIZE: u8 = 8;
const EDGE: i32 = 3;
/// A link as one drawing, 55 along each side. Each run of dark squares is one line, a square thick. An outline of each would
/// be two and a half times as many steps, and Exact draws nothing at all for a path of more than 2,048.
pub(crate) fn drawn(link: &str) -> R<String> {
    let size = Version::new(SIZE);
    let parts = QrSegment::make_segments(link);
    let code = QrCode::encode_segments_advanced(&parts, QrCodeEcc::Low, size, size, None, true)
        .map_err(|_| "That link is too long to draw")?;
    let mut path = String::new();
    for y in 0..code.size() {
        let mut x = 0;
        while x < code.size() {
            let from = x;
            while code.get_module(x, y) {
                x += 1;
            }
            if x > from {
                let _ = write!(path, "M{} {}.5h{}", from + EDGE, y + EDGE, x - from);
            }
            x += 1;
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write as _};

    #[test]
    fn every_pairing_link_is_drawn_the_same_size() {
        for at in ["10.0.0.1:1", "192.168.100.200:65535"] {
            let link = format!("ferry://{at}/?pair={}#{}", "a".repeat(64), "k".repeat(43));
            let path = drawn(&link).unwrap();
            // The corner squares are 7 along, and the last one starts 7 from the far edge.
            assert!(path.starts_with("M3 3.5h7M") && path.contains("M45 3.5h7M"), "{path}");
            let steps = path.matches(['M', 'h']).count();
            assert!((1000..2048).contains(&steps), "Exact would draw nothing for {steps} steps");
        }
        assert!(drawn(&"a".repeat(400)).is_err());
    }

    /// What somebody with no invitation hears at a door on this computer, once its shelf is public.
    fn stranger(name: &str, app: bool) -> String {
        let home = crate::entry::tests::Home::new(name);
        let (at, folder) = (home.0.join("home"), home.0.join("comics").canonicalize().unwrap());
        std::fs::create_dir_all(&at).unwrap();
        home.ask("public", serde_json::json!({})).unwrap();
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let (to, key) = (door.local_addr().unwrap(), disk::key(&at).unwrap());
        let out = app.then(|| Arc::new(AtomicBool::new(true)));
        let pass = Pass { secret: owner::fresh().unwrap(), app, out };
        let (shelf, private) = (Shelf::open(&at, &folder).unwrap(), tls::server().unwrap());
        thread::spawn(move || share::run(shelf, at, key, private, door, pass));
        let mut s = TcpStream::connect(to).unwrap();
        write!(s, "GET /who HTTP/1.1\r\nhost: {to}\r\nconnection: close\r\n\r\n").unwrap();
        let mut said = String::new();
        s.read_to_string(&mut said).unwrap();
        said.lines().next().unwrap_or_default().to_string()
    }
    #[test]
    fn a_public_shelf_is_only_open_to_everybody_where_somebody_shared_it() {
        assert_eq!(stranger("out-shared", false), "HTTP/1.1 200 OK");
        assert_eq!(stranger("out-app", true), "HTTP/1.1 404 Not Here");
    }
}
