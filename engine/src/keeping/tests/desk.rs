//! A server of comics that does as it's told, and remembers what it was asked.
use ferry_core::archive::Writer;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread::{self, sleep},
    time::Duration,
};

/// What the server says about one path.
#[derive(Clone)]
pub(super) enum Says {
    File(Vec<u8>),
    /// A byte at a time, until the server shuts.
    Slowly(Vec<u8>),
    Broken,
    /// It doesn't let you in, and takes its time to say so.
    NoLater,
}
#[derive(Default)]
struct Desk {
    files: BTreeMap<String, Says>,
    shut: bool,
    asked: Vec<String>,
}
pub(super) struct Server {
    desk: Arc<Mutex<Desk>>,
    pub(super) at: String,
}
impl Server {
    pub(super) fn new() -> Server {
        let (door, desk) = (TcpListener::bind("127.0.0.1:0").unwrap(), Arc::new(Mutex::new(Desk::default())));
        let at = format!("http://{}", door.local_addr().unwrap());
        let ours = desk.clone();
        thread::spawn(move || {
            for line in door.incoming() {
                let desk = ours.clone();
                thread::spawn(move || drop(answer(line.unwrap(), &desk)));
            }
        });
        Server { desk, at }
    }
    /// A series with these comics.
    pub(super) fn has(&self, comics: &[(&str, Says)]) {
        let mut desk = self.desk.lock().unwrap();
        let top = "<entry><title>Harbour Lights</title><link rel='subsection' type='application/atom+xml;kind=navigation' href='/opds/series/1'/></entry>";
        desk.files.insert("/opds".into(), feed("Shelf", top));
        let link = |name: &str| {
            format!(
                "<entry><title>{name}</title><link rel='http://opds-spec.org/acquisition' type='application/zip' href='/f/{name}.cbz'/></entry>"
            )
        };
        let all: String = comics.iter().map(|(name, _)| link(name)).collect();
        desk.files.insert("/opds/series/1".into(), feed("Harbour Lights", &all));
        desk.files.extend(comics.iter().map(|(name, says)| (format!("/f/{name}.cbz"), says.clone())));
    }
    pub(super) fn says(&self, name: &str, says: Says) {
        self.desk.lock().unwrap().files.insert(format!("/f/{name}.cbz"), says);
    }
    pub(super) fn loses(&self, name: &str) {
        self.desk.lock().unwrap().files.remove(&format!("/f/{name}.cbz"));
    }
    pub(super) fn shut(&self, yes: bool) {
        self.desk.lock().unwrap().shut = yes;
    }
    pub(super) fn asked(&self) -> usize {
        self.desk.lock().unwrap().asked.len()
    }
}
fn feed(title: &str, rows: &str) -> Says {
    Says::File(format!("<feed xmlns='http://www.w3.org/2005/Atom'><title>{title}</title>{rows}</feed>").into_bytes())
}
fn answer(mut line: TcpStream, desk: &Mutex<Desk>) -> std::io::Result<()> {
    let mut lines = BufReader::new(line.try_clone()?).lines();
    let path = lines.next().unwrap()?.split(' ').nth(1).unwrap().to_string();
    while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
    let says = {
        let mut desk = desk.lock().unwrap();
        desk.asked.push(path.clone());
        if desk.shut { None } else { Some(desk.files.get(&path).cloned()) }
    };
    let head =
        |code: &str, bytes: usize| format!("HTTP/1.1 {code}\r\nconnection: close\r\ncontent-length: {bytes}\r\n\r\n");
    match says {
        None => line.write_all(head("401 No", 0).as_bytes()),
        Some(None) => line.write_all(head("404 No", 0).as_bytes()),
        Some(Some(Says::NoLater)) => {
            sleep(Duration::from_secs(1));
            line.write_all(head("401 No", 0).as_bytes())
        }
        Some(Some(Says::Broken)) => line.write_all(head("500 No", 0).as_bytes()),
        Some(Some(Says::File(raw))) => line.write_all(&[head("200 OK", raw.len()).as_bytes(), &raw].concat()),
        Some(Some(Says::Slowly(raw))) => {
            line.write_all(head("200 OK", raw.len()).as_bytes())?;
            for byte in raw.chunks(1) {
                if desk.lock().unwrap().shut {
                    break;
                }
                line.write_all(byte)?;
                sleep(Duration::from_millis(20));
            }
            Ok(())
        }
    }
}
pub(super) fn comic(n: u8) -> Says {
    Says::File(raw(n))
}
pub(super) fn slowly(n: u8) -> Says {
    Says::Slowly(raw(n))
}
fn raw(n: u8) -> Vec<u8> {
    let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0".to_vec();
    picture.resize(5000, n);
    let mut writer = Writer::default();
    let mut raw = writer.add("1.png", &picture).unwrap();
    raw.extend(picture);
    raw.extend(writer.finish().unwrap());
    raw
}
