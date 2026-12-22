#![forbid(unsafe_code)]
//! ferry: opens, checks, shares and copies a folder of comics. Looking, checking and sharing never change your files.
mod cbz;
mod copy;
mod scan;
mod seal;
mod share;
mod shelf;
use scan::Look;
use shelf::Shelf;
use std::{
    env,
    error::Error,
    net::{TcpListener, UdpSocket},
    path::{Path, PathBuf},
    process::ExitCode,
};

pub type R<T> = Result<T, Box<dyn Error + Send + Sync>>;
pub fn no(why: &str) -> Box<dyn Error + Send + Sync> {
    why.into()
}
pub fn size(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.0} MB", n / 1e6)
    } else {
        format!("{:.0} KB", n / 1e3)
    }
}

const HELP: &str = "ferry look  FOLDER          What's in it, without unpacking anything
ferry check FOLDER          Read every page again, and say if any changed
ferry share FOLDER          Read it in your browser. Add --home to share with your network
ferry copy  LINK FOLDER     Copy a shelf somebody is sharing

  --name NAME       What your shelf is called
  --port NUMBER     7077 unless you say otherwise
  --keep-free GB    Disk space to leave alone when copying. 2 unless you say otherwise
  --hands NUMBER    How many files to read at once
  --again           Read every file, even ones that haven't changed
  --data FOLDER     Where Ferry keeps its key and index";

struct Args {
    words: Vec<String>,
    set: Vec<(String, String)>,
}
impl Args {
    fn read() -> R<Args> {
        let (mut a, mut it) = (Args { words: vec![], set: vec![] }, env::args().skip(1));
        while let Some(x) = it.next() {
            match x.as_str() {
                "--home" | "--again" => a.set.push((x, String::new())),
                "--name" | "--port" | "--keep-free" | "--hands" | "--data" => {
                    let v = it.next().ok_or_else(|| no(&format!("{x} needs something after it")))?;
                    a.set.push((x, v))
                }
                _ if x.starts_with("--") => return Err(no(&format!("I don't know {x}\n\n{HELP}"))),
                _ => a.words.push(x),
            }
        }
        Ok(a)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.set.iter().rev().find(|x| x.0 == k).map(|x| x.1.as_str())
    }
    fn number<T: std::str::FromStr>(&self, k: &str) -> R<Option<T>> {
        self.get(k).map(|v| v.parse().map_err(|_| no(&format!("{k} needs a number")))).transpose()
    }
}
fn data(a: &Args) -> R<PathBuf> {
    if let Some(d) = a.get("--data") {
        return Ok(d.into());
    }
    let home = env::home_dir().ok_or_else(|| no("I can't find your home folder. Use --data"))?;
    Ok(if cfg!(target_os = "macos") {
        home.join("Library/Application Support/ferry")
    } else {
        env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from).join("ferry")
    })
}
fn many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn run() -> R<ExitCode> {
    let a = Args::read()?;
    let word = |i: usize| a.words.get(i).map(String::as_str);
    let (Some(what), Some(at)) = (word(0), word(1)) else {
        println!("{HELP}");
        return Ok(ExitCode::from(u8::from(word(0).is_some())));
    };
    let home = data(&a)?;
    if what == "copy" {
        let to = word(2).ok_or_else(|| no("Copy it where? ferry copy LINK FOLDER"))?;
        let keep = a.number::<f64>("--keep-free")?.unwrap_or(2.0).max(0.0) * 1e9;
        let d = copy::copy(at, Path::new(to), &home, keep as u64, |s| println!("{s}"))?;
        println!(
            "Copied {} from {}. {} fetched, {} already here{}",
            many(d.copied, "work"),
            if d.name.is_empty() { "that shelf" } else { &d.name },
            size(d.fetched),
            size(d.reused),
            if d.had > 0 { format!(", and {} you already had", many(d.had, "work")) } else { String::new() }
        );
        return Ok(ExitCode::SUCCESS);
    }
    if !matches!(what, "look" | "check" | "share") {
        return Err(no(&format!("I don't know “{what}”\n\n{HELP}")));
    }
    let root = Path::new(at).canonicalize().map_err(|_| no(&format!("I can't find {at}")))?;
    if !root.is_dir() {
        return Err(no(&format!("{at} isn't a folder")));
    }
    let shelf = Shelf::open(&home, &root)?;
    let look = if what == "check" {
        Look::Check
    } else if a.get("--again").is_some() {
        Look::Again
    } else {
        Look::New
    };
    let r = scan::scan(&shelf, look, a.number("--hands")?)?;
    let ((pages, bytes, twice), works) = (shelf.totals()?, shelf.works()?);
    println!(
        "{}, {}, {}{}",
        many(works.len(), "work"),
        many(pages as usize, "page"),
        size(bytes),
        if twice > 0 { format!(". {} of that is repeated pages", size(twice)) } else { String::new() }
    );
    let secs = r.took.as_secs_f64();
    println!(
        "Read {} of {} in {secs:.2} s{}",
        r.read,
        many(r.files, "file"),
        if r.bytes > 50_000_000 {
            format!(", {}/s with {}", size((r.bytes as f64 / secs) as u64), many(r.hands, "hand"))
        } else {
            String::new()
        }
    );
    if r.later > 0 {
        println!("Skipped {} this version can't read yet: RAR, 7z, PDF or EPUB", many(r.later, "file"))
    }
    let show = |p: &Path| p.strip_prefix(&root).unwrap_or(p).display().to_string();
    for (p, t) in shelf.troubles()? {
        println!("  ! {}: {}", show(&p), t.replace('\n', "; "))
    }
    match what {
        "check" => {
            if r.gone > 0 {
                println!("{} gone since last time", many(r.gone, "file"))
            }
            for p in &r.edited {
                println!("  ~ {}: edited since last time", show(p))
            }
            for (p, which) in &r.rotten {
                println!(
                    "  ✗ {}: damaged on the disk{}. Nobody edited it, but its bytes changed",
                    show(p),
                    if which.is_empty() { String::new() } else { format!(" ({which})") }
                )
            }
            if r.rotten.is_empty() { println!("Every page is what it was") } else { return Ok(ExitCode::from(1)) }
        }
        "share" => {
            let key = seal::Key::load(&home)?;
            let name = a.get("--name").unwrap_or("My shelf");
            let (n, sealed) = share::publish(&shelf, &key, name)?;
            let port = a.number("--port")?.unwrap_or(7077);
            let open = a.get("--home").is_some();
            let door = TcpListener::bind((if open { "0.0.0.0" } else { "127.0.0.1" }, port))
                .map_err(|e| no(&format!("I can't use port {port}: {e}. Try --port")))?;
            let port = door.local_addr()?.port();
            println!(
                "\nSharing {}{}. Read it here:\n  http://localhost:{port}/",
                many(n, "work"),
                if sealed > 0 { format!(", {sealed} with the publisher's own seal") } else { String::new() }
            );
            if open {
                // Nothing is sent. This only asks which address the computer would use.
                let me = UdpSocket::bind("0.0.0.0:0")
                    .and_then(|s| {
                        s.connect("192.0.2.1:9")?;
                        s.local_addr()
                    })
                    .map_or("YOUR-ADDRESS".into(), |x| x.ip().to_string());
                println!("\nAnyone on your network can copy it:\n  ferry copy 'http://{me}:{port}/#{}' FOLDER", key.id)
            } else {
                println!(
                    "\nOnly this computer can see it. Add --home to share with your network. From here:\n  ferry copy 'http://127.0.0.1:{port}/#{}' FOLDER",
                    key.id
                )
            }
            share::run(shelf, home, key.id, door)?;
        }
        _ => {}
    }
    Ok(ExitCode::SUCCESS)
}
fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("{e}");
        ExitCode::from(2)
    })
}
