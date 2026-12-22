//! Hands out pages straight from the files they're in. Anyone can ask, so every request is treated as hostile.
use crate::{
    R, cbz,
    seal::{self, Key, Print, hex, sha},
    shelf::{Shelf, Stamp},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    net::{IpAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const GUESTS: usize = 256;
/// One address can't take every place. A browser uses about 6 and `ferry copy` uses 5.
const EACH: usize = 32;
const PATIENCE: Duration = Duration::from_secs(15);

/// Signs a list for every work, and one shelf that points at them all. A publisher's own seal is passed on untouched.
pub fn publish(shelf: &Shelf, key: &Key, name: &str) -> R<(usize, usize)> {
    let (mut out, mut sealed) = (vec![], 0);
    for w in shelf.works()? {
        let theirs = w.sealed.and_then(|raw| {
            let by = seal::claimed(&raw)?;
            let r = seal::signed(&raw, &by).ok()?;
            Some((raw, by, r["title"].as_str()?.to_string()))
        });
        let (raw, by, title) = match theirs {
            Some(t) => {
                sealed += 1;
                t
            }
            None if w.pages.len() > 5000 => continue,
            None => {
                let pages: Vec<Value> = w
                    .pages
                    .iter()
                    .map(|p| json!({ "print": hex(&p.print), "type": p.kind, "bytes": p.bytes }))
                    .collect();
                (key.seal(&json!({ "kind": "release", "by": key.id, "title": w.title, "number": 1, "docks": [], "pages": pages })), key.id.clone(), w.title.clone())
            }
        };
        let print = sha(&raw);
        let mut item = json!({ "from": by, "release": hex(&print), "title": title });
        if let Some(s) = w.series {
            item["series"] = s.into()
        }
        out.push((print, raw, item.to_string()));
    }
    let items: Vec<Value> = out.iter().map(|x| serde_json::from_str(&x.2)).collect::<Result<_, _>>()?;
    // The number goes up only when something really changed.
    let now = hex(&sha(json!([name, items]).to_string().as_bytes()));
    let last: u64 = shelf.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
    let number = if shelf.own("was")?.as_deref() == Some(&now) { last } else { last + 1 };
    let list = key.seal(&json!({ "kind": "library", "by": key.id, "name": name, "number": number, "items": items }));
    shelf.publish(&out)?;
    shelf.set("library", std::str::from_utf8(&list)?)?;
    shelf.set("number", &number.to_string())?;
    shelf.set("was", &now)?;
    Ok((out.len(), sealed))
}

struct Site {
    shelves: Mutex<Vec<Shelf>>,
    home: PathBuf,
    first: Mutex<Shelf>,
    id: String,
    guests: Mutex<HashMap<IpAddr, usize>>,
}
impl Site {
    /// Each guest borrows a way into the index and gives it back, so nobody waits for anybody else.
    fn with<T>(&self, f: impl FnOnce(&Shelf) -> R<T>) -> R<T> {
        let spare = self.shelves.lock().expect("lock").pop();
        let mine = match spare {
            Some(s) => s,
            None => self.first.lock().expect("lock").again(&self.home)?,
        };
        let out = f(&mine);
        let mut all = self.shelves.lock().expect("lock");
        if all.len() < 16 {
            all.push(mine)
        }
        out
    }
}

/// Another website could point its own name at your computer to read your shelf. Only plain addresses and names on your own network get in.
fn welcome(host: &str) -> bool {
    let name = if let Some(v6) = host.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        host.rsplit_once(':').map_or(host, |(n, _)| n)
    };
    name.parse::<IpAddr>().is_ok()
        || name.eq_ignore_ascii_case("localhost")
        || name.to_ascii_lowercase().ends_with(".local")
}
struct Asked {
    path: String,
    from: u64,
    head: bool,
    stay: bool,
}
/// Reads one request, up to 8 KB and 15 seconds. `Err` is what to answer.
fn listen(s: &mut TcpStream, kept: &mut Vec<u8>) -> Result<Option<Asked>, &'static str> {
    let (began, mut b) = (Instant::now(), [0; 2048]);
    let end = loop {
        if let Some(i) = kept.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if kept.len() > 8192 {
            return Err("431 Too Much");
        }
        if began.elapsed() > PATIENCE {
            return Ok(None);
        }
        match s.read(&mut b) {
            Ok(0) | Err(_) => return Ok(None),
            Ok(n) => kept.extend(&b[..n]),
        }
    };
    let head: Vec<u8> = kept.drain(..end + 4).collect();
    let head = std::str::from_utf8(&head).map_err(|_| "400 Bad Request")?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, path, version) = (first.next().unwrap_or(""), first.next().unwrap_or(""), first.next().unwrap_or(""));
    let find = |k: &str| {
        head.split("\r\n")
            .skip(1)
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.trim())
    };
    if !matches!(method, "GET" | "HEAD")
        || find("content-length").is_some_and(|n| n != "0")
        || find("transfer-encoding").is_some()
    {
        return Err("405 Only Reading");
    }
    if !find("host").is_some_and(welcome) {
        return Err("403 Wrong Name");
    }
    let from = find("range").and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok()).unwrap_or(0);
    Ok(Some(Asked {
        path: path.split('?').next().unwrap_or("").to_string(),
        from,
        head: method == "HEAD",
        stay: version == "HTTP/1.1" && !find("connection").is_some_and(|c| c.eq_ignore_ascii_case("close")),
    }))
}

enum Body {
    Bytes(Vec<u8>),
    Part(File, u64, u64),
}
/// On Linux this never brings the page into our program: the disk hands it to the network. Elsewhere it goes through in large pieces.
fn pour(f: &mut File, start: u64, n: u64, to: &mut TcpStream) -> io::Result<()> {
    f.seek(SeekFrom::Start(start))?;
    let mut f = f.take(n);
    #[cfg(target_os = "linux")]
    let sent = io::copy(&mut f, to)?;
    #[cfg(not(target_os = "linux"))]
    let sent = {
        let (mut b, mut sent) = (vec![0; (256 << 10).min(n as usize + 1)], 0);
        loop {
            let k = f.read(&mut b)?;
            if k == 0 {
                break sent;
            }
            to.write_all(&b[..k])?;
            sent += k as u64
        }
    };
    if sent == n { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}
fn answer(site: &Site, path: &str) -> R<Option<(Body, String, bool)>> {
    let text = |s: &str, kind: &str| Ok(Some((Body::Bytes(s.as_bytes().to_vec()), kind.to_string(), false)));
    match path {
        "/" => return text(include_str!("page.html"), "text/html; charset=utf-8"),
        "/shelf.js" => return text(include_str!("shelf.js"), "text/javascript"),
        "/ferry.js" => return text(include_str!("../../prototype/ferry.js"), "text/javascript"),
        "/who" => return text(&site.id, "text/plain"),
        "/library.json" => return text(&site.with(|s| s.own("library"))?.unwrap_or_default(), "application/json"),
        _ => {}
    }
    let Some((what, print)) =
        path.strip_prefix('/').and_then(|p| p.split_once('/')).and_then(|(w, p)| Some((w, seal::unhex(p)?)))
    else {
        return Ok(None);
    };
    let print: Print = print;
    if what == "r" {
        return Ok(site.with(|s| s.release(&print))?.map(|raw| (Body::Bytes(raw), "application/json".into(), true)));
    }
    if what != "f" {
        return Ok(None);
    }
    for p in site.with(|s| s.places(&print))? {
        // If the file changed since we read it, those bytes may be something else now. Try the next place.
        let Ok(f) = File::open(&p.path) else { continue };
        let now = Stamp::of(&f.metadata()?);
        if now.size != p.stamp.size || (p.stamp.changed != -1 && now != p.stamp) {
            continue;
        }
        let x = p.found;
        if !x.squeezed {
            return Ok(Some((Body::Part(f, x.start, x.packed), x.page.kind, true)));
        }
        if let Ok(b) = cbz::bytes(&f, x.start, x.packed, x.page.bytes, true) {
            return Ok(Some((Body::Bytes(b), x.page.kind, true)));
        }
    }
    Ok(None)
}
fn serve(site: &Site, s: &mut TcpStream) -> io::Result<()> {
    s.set_read_timeout(Some(PATIENCE))?;
    s.set_write_timeout(Some(PATIENCE * 2))?;
    s.set_nodelay(true)?;
    let mut kept = vec![];
    loop {
        let q = match listen(s, &mut kept) {
            Ok(Some(q)) => q,
            Ok(None) => return Ok(()),
            Err(e) => return write!(s, "HTTP/1.1 {e}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"),
        };
        let found = answer(site, &q.path).unwrap_or_else(|e| {
            eprintln!("ferry: {e}");
            None
        });
        let Some((body, kind, forever)) = found else {
            write!(s, "HTTP/1.1 404 Not Here\r\ncontent-length: 0\r\n\r\n")?;
            if q.stay {
                continue;
            }
            return Ok(());
        };
        let size = match &body {
            Body::Bytes(b) => b.len() as u64,
            Body::Part(_, _, n) => *n,
        };
        let from = if q.from < size { q.from } else { 0 };
        let mut h = format!(
            "HTTP/1.1 {}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\naccept-ranges: bytes\r\nx-content-type-options: nosniff\r\nreferrer-policy: no-referrer\r\ncross-origin-resource-policy: same-origin\r\ncache-control: {}\r\n",
            if from > 0 { "206 Partial Content" } else { "200 OK" },
            size - from,
            if forever { "public, max-age=31536000, immutable" } else { "no-cache" }
        );
        if from > 0 {
            h += &format!("content-range: bytes {from}-{}/{size}\r\n", size - 1)
        }
        h += if kind.starts_with("text/html") {
            "content-security-policy: default-src 'none'; script-src 'self'; connect-src 'self'; img-src blob:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\r\n"
        } else {
            "content-security-policy: default-src 'none'; sandbox\r\n\r\n"
        };
        s.write_all(h.as_bytes())?;
        if !q.head {
            match body {
                Body::Bytes(b) => s.write_all(&b[from as usize..])?,
                Body::Part(mut f, start, n) => pour(&mut f, start + from, n - from, s)?,
            }
        }
        if !q.stay {
            return Ok(());
        }
    }
}
fn enter(all: &mut HashMap<IpAddr, usize>, who: IpAddr) -> bool {
    if all.values().sum::<usize>() >= GUESTS || all.get(&who).is_some_and(|n| *n >= EACH) {
        return false;
    }
    *all.entry(who).or_default() += 1;
    true
}
fn leave(all: &mut HashMap<IpAddr, usize>, who: IpAddr) {
    if let Some(n) = all.get_mut(&who) {
        *n -= 1;
        if *n == 0 {
            all.remove(&who);
        }
    }
}
/// One thread for each guest. They mostly wait for the network, so a couple of hundred is fine, and past that we say we're busy.
pub fn run(shelf: Shelf, home: PathBuf, id: String, door: TcpListener) -> R<()> {
    let site =
        Arc::new(Site { shelves: Mutex::default(), home, first: Mutex::new(shelf), id, guests: Mutex::default() });
    for s in door.incoming() {
        let Ok(mut s) = s else {
            thread::sleep(Duration::from_millis(20));
            continue;
        };
        let Ok(who) = s.peer_addr().map(|a| a.ip()) else { continue };
        if !enter(&mut site.guests.lock().expect("lock"), who) {
            let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
            let _ =
                s.write_all(b"HTTP/1.1 503 Busy\r\nretry-after: 1\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            continue;
        }
        let site = site.clone();
        thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&site, &mut s)));
            drop(s);
            leave(&mut site.guests.lock().expect("lock"), who)
        });
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_address_cant_take_every_place() {
        let (mut all, a, b) = (HashMap::new(), IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        assert_eq!((0..500).filter(|_| enter(&mut all, a)).count(), EACH);
        assert!(enter(&mut all, b));
        (0..EACH).for_each(|_| leave(&mut all, a));
        assert!(enter(&mut all, a));
        assert_eq!(all.len(), 2)
    }
    #[test]
    fn only_plain_names_get_in() {
        for ok in ["localhost:7077", "192.168.1.5:7077", "[::1]:7077", "kitchen.local"] {
            assert!(welcome(ok), "{ok}")
        }
        for no in ["evil.example", "evil.example:7077", "localhost.evil.example", ""] {
            assert!(!welcome(no), "{no}")
        }
    }
}
