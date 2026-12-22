//! Copies somebody's shelf into a folder. It checks everything will fit first, and every page before it's saved. Stop it at any moment and run it again.
use crate::{
    R, cbz, no,
    scan::{self, Look},
    seal::{self, Page, hex, sha},
    shelf::Shelf,
    size,
};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::BufRead,
    io::{BufReader, BufWriter, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::sync_channel,
    },
    thread,
    time::Duration,
};

const HANDS: usize = 4;
/// One open line to a ferry, kept open between pages.
struct Line {
    host: String,
    on: Option<BufReader<TcpStream>>,
}
impl Line {
    fn new(host: &str) -> Line {
        Line { host: host.into(), on: None }
    }
    fn get(&mut self, path: &str, most: u64) -> R<Vec<u8>> {
        for last in [false, true] {
            match self.ask(path, most) {
                Ok(b) => return Ok(b),
                Err(e) => {
                    self.on = None;
                    if last {
                        return Err(e);
                    }
                }
            }
        }
        unreachable!()
    }
    fn ask(&mut self, path: &str, most: u64) -> R<Vec<u8>> {
        if self.on.is_none() {
            let s = TcpStream::connect(&self.host)?;
            s.set_read_timeout(Some(Duration::from_secs(20)))?;
            s.set_write_timeout(Some(Duration::from_secs(20)))?;
            s.set_nodelay(true)?;
            self.on = Some(BufReader::new(s))
        }
        let s = self.on.as_mut().expect("just opened");
        s.get_mut().write_all(format!("GET {path} HTTP/1.1\r\nhost: {}\r\n\r\n", self.host).as_bytes())?;
        let (mut code, mut len, mut head) = (String::new(), None, s.by_ref().take(16 << 10));
        loop {
            let mut l = String::new();
            if head.read_line(&mut l)? == 0 {
                return Err(no("it hung up"));
            }
            let l = l.trim_end();
            if l.is_empty() {
                break;
            }
            if code.is_empty() {
                code = l.split(' ').nth(1).unwrap_or("").into()
            } else if let Some((k, v)) = l.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                len = v.trim().parse::<u64>().ok()
            }
        }
        let len = len.ok_or_else(|| no("it didn't say how much it was sending"))?;
        if len > most {
            return Err(no("it tried to send more than it promised"));
        }
        let mut b = Vec::new();
        s.take(len).read_to_end(&mut b)?;
        if b.len() as u64 != len {
            return Err(no("it hung up"));
        }
        if code == "200" { Ok(b) } else { Err(no("it doesn't have that")) }
    }
}
/// A stranger chose this name. What comes out is one ordinary file name and nothing else.
pub fn clean(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_control()
                || "/\\:*?\"<>|".contains(c)
                || ('\u{202a}'..='\u{202e}').contains(&c)
                || ('\u{2066}'..='\u{2069}').contains(&c)
            {
                ' '
            } else {
                c
            }
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_matches(|c| c == '.' || c == ' ');
    let mut end = s.len().min(120);
    while !s.is_char_boundary(end) {
        end -= 1
    }
    let s = s[..end].trim_end_matches(['.', ' ']);
    if s.is_empty() { "Untitled".into() } else { s.into() }
}
fn free(dir: &Path) -> R<u64> {
    let v = rustix::fs::statvfs(dir)?;
    Ok(v.f_bavail * v.f_frsize)
}
fn fits(dir: &Path, need: u64, keep: u64) -> R<()> {
    let have = free(dir)?;
    if need.saturating_add(keep) <= have {
        Ok(())
    } else {
        Err(no(&format!(
            "This needs {}, and {} is free. Ferry always leaves {} alone. Nothing was changed",
            size(need),
            size(have),
            size(keep)
        )))
    }
}
/// Give a finished file its name in one step, without ever replacing something that's already there.
fn name(part: &Path, dir: &Path, title: &str) -> R<PathBuf> {
    for n in 1..10_000 {
        let to = dir.join(if n == 1 { format!("{title}.cbz") } else { format!("{title} ({n}).cbz") });
        // A hard link fails if the name is taken. Some USB sticks can't do links, so there we look first.
        match fs::hard_link(part, &to) {
            Ok(()) => {
                fs::remove_file(part)?;
                return Ok(to);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) if to.exists() => continue,
            Err(_) => {
                fs::rename(part, &to)?;
                return Ok(to);
            }
        }
    }
    Err(no("too many files with that name"))
}
struct Job {
    raw: Vec<u8>,
    pages: Vec<Page>,
    title: String,
    dir: PathBuf,
}
pub struct Done {
    pub copied: usize,
    pub had: usize,
    pub fetched: u64,
    pub reused: u64,
    pub name: String,
}

pub fn copy(link: &str, root: &Path, home: &Path, keep: u64, say: impl Fn(&str)) -> R<Done> {
    let rest = link.strip_prefix("http://").ok_or_else(|| no("Links start with http:// for now. HTTPS comes next"))?;
    let (host, by) = rest
        .split_once('#')
        .filter(|(_, k)| k.len() == 43)
        .ok_or_else(|| no("That link is missing its key. Copy the whole line that `ferry share` printed"))?;
    let host = host.trim_end_matches('/');
    let host = if host.contains(':') { host.to_string() } else { format!("{host}:80") };
    fs::create_dir_all(root)?;
    let root = root.canonicalize()?;
    let shelf = Shelf::open(home, &root)?;
    sweep(&root);
    scan::scan(&shelf, Look::New, None)?;
    let mut line = Line::new(&host);
    let list = seal::signed(&line.get("/library.json", 16 << 20)?, by)?;
    let items = list["items"].as_array().filter(|_| list["kind"] == "library").ok_or_else(|| no("not a shelf"))?;
    let have: HashSet<_> = shelf.works()?.into_iter().filter_map(|w| w.sealed.map(|s| sha(&s))).collect();
    let (mut jobs, mut done) =
        (vec![], Done { copied: 0, had: 0, fetched: 0, reused: 0, name: clean(list["name"].as_str().unwrap_or("")) });
    for i in items {
        let (from, print) =
            i["from"].as_str().zip(i["release"].as_str().and_then(seal::unhex)).ok_or_else(|| no("bad shelf"))?;
        if have.contains(&print) {
            done.had += 1;
            continue;
        }
        let raw = line.get(&format!("/r/{}", hex(&print)), 4 << 20)?;
        if sha(&raw) != print {
            return Err(no("a list was changed on the way"));
        }
        let r = seal::signed(&raw, from)?;
        let dir = match i["series"].as_str() {
            Some(s) => root.join(clean(s)),
            None => root.clone(),
        };
        jobs.push(Job { pages: seal::pages(&r)?, title: clean(r["title"].as_str().unwrap_or("")), raw, dir });
    }
    let weigh = |j: &Job| j.pages.iter().map(|p| p.bytes + 160).sum::<u64>() + j.raw.len() as u64 + 4096;
    let need: u64 = jobs.iter().map(weigh).sum();
    fits(&root, need, keep)?;
    if !jobs.is_empty() {
        say(&format!("{} to copy, {}. {} free", jobs.len(), size(need), size(free(&root)?)))
    }
    for j in &jobs {
        fits(&root, weigh(j), keep)?; // something else may be filling the disk too
        fs::create_dir_all(&j.dir)?;
        let part = j.dir.join(format!(".ferry-{}.part", std::process::id()));
        let out = one(j, &part, &shelf, home, &host);
        let (fetched, reused) = out.inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })?;
        let to = name(&part, &j.dir, &j.title)?;
        File::open(&j.dir)?.sync_all()?; // the name survives a power cut too
        scan::add(&shelf, &to)?; // read back from the disk, so its pages can be reused by the next chapter
        done.copied += 1;
        done.fetched += fetched;
        done.reused += reused;
        say(&format!("  {}", to.strip_prefix(&root).unwrap_or(&to).display()));
    }
    scan::scan(&shelf, Look::New, None)?;
    Ok(done)
}
/// Pages arrive in any order, from a few lines at once. One hand saves them.
fn one(j: &Job, part: &Path, shelf: &Shelf, home: &Path, host: &str) -> R<(u64, u64)> {
    let mut out = cbz::Writer::new(BufWriter::with_capacity(1 << 20, File::create(part)?));
    let (next, stop, mut fetched, mut reused) = (AtomicUsize::new(0), AtomicBool::new(false), 0, 0);
    thread::scope(|s| -> R<()> {
        let (tell, hear) = sync_channel::<Result<(usize, Vec<u8>, bool), String>>(HANDS);
        for _ in 0..HANDS.min(j.pages.len()) {
            let (tell, next, stop, mine) = (tell.clone(), &next, &stop, shelf.again(home)?);
            s.spawn(move || {
                let mut line = Line::new(host);
                while !stop.load(Relaxed) {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(p) = j.pages.get(i) else { break };
                    let got = match local(&mine, p) {
                        Some(b) => Ok((i, b, true)),
                        None => line
                            .get(&format!("/f/{}", hex(&p.print)), p.bytes)
                            .and_then(|b| {
                                if sha(&b) != p.print {
                                    Err(no("a page was changed on the way"))
                                } else if cbz::kind(&b) != Some(p.kind.as_str()) {
                                    Err(no("it says it's a picture and it isn't"))
                                } else {
                                    Ok((i, b, false))
                                }
                            })
                            .map_err(|e| format!("{}, page {}: {e}", j.title, i + 1)),
                    };
                    if tell.send(got).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tell);
        let work = || -> R<()> {
            for got in hear {
                let (i, b, had) = got?;
                let p = &j.pages[i];
                out.add(&format!("{:04}.{}", i + 1, seal::ending(&p.kind).unwrap_or("jpg")), &b)?;
                if had { reused += b.len() as u64 } else { fetched += b.len() as u64 }
            }
            Ok(())
        };
        let r = work();
        stop.store(true, Relaxed);
        r
    })?;
    let xml: String =
        j.title.chars().map(|c| if "<>&\"".contains(c) { format!("&#{};", c as u32) } else { c.into() }).collect();
    out.add("ComicInfo.xml", format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo><Title>{xml}</Title><PageCount>{}</PageCount></ComicInfo>", j.pages.len()).as_bytes())?;
    out.add(cbz::SEAL, &j.raw)?;
    out.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok((fetched, reused))
}
/// Already on this disk, in any chapter? Then don't fetch it, but do check it.
fn local(shelf: &Shelf, p: &Page) -> Option<Vec<u8>> {
    shelf.places(&p.print).ok()?.into_iter().find_map(|x| {
        let f = File::open(&x.path).ok()?;
        cbz::bytes(&f, x.found.start, x.found.packed, x.found.page.bytes, x.found.squeezed)
            .ok()
            .filter(|b| sha(b) == p.print)
    })
}
/// Half-finished files left by a copy that was cut off. Only names this program makes.
fn sweep(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        match e.file_type() {
            Ok(t) if t.is_dir() => sweep(&e.path()),
            Ok(t) if t.is_file() && n.starts_with(".ferry-") && n.ends_with(".part") => {
                let _ = fs::remove_file(e.path());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_strangers_name_cant_go_anywhere() {
        for (n, want) in [
            ("../../etc/passwd", "etc passwd"),
            ("..", "Untitled"),
            ("a\0b/c", "a b c"),
            (".hidden", "hidden"),
            ("Chapter 1: “Fog”", "Chapter 1 “Fog”"),
            ("cbz.\u{202e}gpj", "cbz. gpj"),
        ] {
            assert_eq!(clean(n), want)
        }
        assert!(clean(&"é".repeat(400)).len() <= 120)
    }
}
