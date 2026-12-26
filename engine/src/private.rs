//! Ferry inside an app. The screens ask for actions directly. Only pictures go through a door, because that's how a
//! screen loads them, and nobody else on the phone knows the way in.
use crate::{
    R,
    actions::{self, Asked},
    coming::{self, Note},
    copy::{Copier, Done, KEEP},
    disk, keeping,
    owner::{self, Pass},
    scan::{self, Look},
    share,
    shelf::Shelf,
    sign, tls,
};
use serde_json::{Map, Value, json};
use std::{
    cell::Cell,
    net::{SocketAddr, TcpListener, TcpStream},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::Duration,
};

/// One folder, open in one app.
pub struct Private {
    room: Room,
    door: Option<(SocketAddr, String)>,
}
impl Private {
    /// Looks at what changed in the folder, and says where its pictures are, like `http://127.0.0.1:5000/a1b2`.
    ///
    /// Do this at the start, after adding files, and whenever the app comes back to the front. A phone shuts the door
    /// while an app sleeps, so this opens another if it has to. `called` is what your other devices show for this one.
    pub fn open(&mut self, called: &str) -> R<String> {
        let Room { folder, home, .. } = &self.room;
        std::fs::create_dir_all(folder)?;
        let shelf = Shelf::open(home, &folder.canonicalize()?)?;
        shelf.set("called", called)?;
        scan::scan(&shelf, Look::New, None)?;
        let (key, name) = (disk::key(home)?, shelf.own("name")?);
        sign::publish(&shelf, &key, name.as_deref().unwrap_or("My shelf"))?;
        let open = |(at, _): &&(SocketAddr, String)| TcpStream::connect_timeout(at, Duration::from_millis(200)).is_ok();
        let (at, pass) = match self.door.as_ref().filter(open) {
            Some(door) => door,
            None => {
                let pass = owner::fresh()?;
                let door = TcpListener::bind(("127.0.0.1", 0))?;
                let at = door.local_addr()?;
                let (home, private, inside) = (home.clone(), tls::server()?, Pass { secret: pass.clone(), app: true });
                thread::spawn(move || share::run(shelf, home, key, private, door, inside));
                self.door.insert((at, pass))
            }
        };
        let at = format!("http://{at}/{pass}");
        self.room.carry_on();
        Ok(at)
    }
    /// A folder of comics, and where to keep Ferry's key and index. Nothing happens until [`Private::open`].
    pub fn new(folder: PathBuf, home: PathBuf) -> Private {
        Private { room: Room { folder, home, worker: Arc::default() }, door: None }
    }
    /// Whether it's these two folders that are open.
    pub fn is(&self, folder: &Path, home: &Path) -> bool {
        self.room.folder == folder && self.room.home == home
    }
    /// Where to ask for things. It can be kept, so a long question doesn't hold up opening.
    pub fn room(&self) -> Room {
        self.room.clone()
    }
}

/// How long to leave somebody who can't be reached, before trying them again. It doubles each time.
const FIRST: Duration = Duration::from_secs(5);
const LONGEST: Duration = Duration::from_secs(300);

/// Whether somebody is copying, and whether they've been asked to look again.
#[derive(Default)]
struct Worker {
    now: Mutex<(bool, bool)>,
    asked: Condvar,
}
/// An open folder, to ask for things in.
#[derive(Clone)]
pub struct Room {
    folder: PathBuf,
    home: PathBuf,
    worker: Arc<Worker>,
}
impl Room {
    /// Does one action, the same as the command line would. Copying goes on by itself, so nobody waits for it.
    pub fn ask(&self, name: &str, told: &Map<String, Value>) -> R<Value> {
        let action = actions::find(name).ok_or_else(|| format!("I don't know “{name}”"))?;
        let (copies, mut told) = (matches!(name, "copy" | "resume" | "keep"), told.clone());
        if copies {
            told.insert("later".into(), json!(true));
        }
        let said = action.run(&Asked { folder: &self.folder, home: &self.home, told: &told, say: &|_| {} })?;
        // What waited for a server can go on once it's connected again.
        if copies || name == "connect" {
            self.carry_on();
        }
        Ok(said.data)
    }
    #[cfg(test)]
    pub(crate) fn copying(&self) -> bool {
        self.worker.now.lock().unwrap_or_else(PoisonError::into_inner).0
    }
    /// One worker copies whatever isn't paused, and keeps trying until it's all here.
    fn carry_on(&self) {
        let mut now = self.worker.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.1 = true;
        if now.0 {
            self.worker.asked.notify_one();
            return;
        }
        now.0 = true;
        let room = self.clone();
        thread::spawn(move || room.work());
    }
    fn work(&self) {
        let mut wait = FIRST;
        loop {
            self.worker.now.lock().unwrap_or_else(PoisonError::into_inner).1 = false;
            let (moved, more) = catch_unwind(AssertUnwindSafe(|| self.once())).unwrap_or((false, true));
            let mut now = self.worker.now.lock().unwrap_or_else(PoisonError::into_inner);
            if !more && !now.1 {
                now.0 = false;
                return;
            }
            wait = if moved { FIRST } else { wait };
            if !now.1 {
                now = self.worker.asked.wait_timeout(now, wait).unwrap_or_else(PoisonError::into_inner).0;
            }
            wait = if now.1 { FIRST } else { (wait * 2).min(LONGEST) };
        }
    }
    /// Goes round everybody once. Says whether anything came, and whether there's more to come.
    fn once(&self) -> (bool, bool) {
        let Ok(shelf) = self.folder.canonicalize().map_err(Into::into).and_then(|f| Shelf::open(&self.home, &f)) else {
            return (false, true);
        };
        let copier = Copier { shelf: &shelf, home: &self.home, keep: KEEP, say: &|_| {} };
        // Why it stopped is written beside the chapter, where `coming` finds it.
        let fetched = Cell::new(0);
        let copy = || {
            let mut done = Done::default();
            let _ = copier.carry_on(&mut done);
            fetched.set(fetched.get() + done.fetched);
        };
        let waiting = |any: &dyn Fn(&Note) -> bool| {
            coming::all(&shelf).is_ok_and(|all| all.iter().any(|n| !n.held(&shelf.root) && any(n)))
        };
        copy();
        let new = || {
            if waiting(&|n| n.why(&shelf.root).is_none()) {
                copy();
            }
        };
        let kept = keeping::carry_on(&copier, &new).unwrap_or(0);
        let more = waiting(&|_| true) || keeping::more(&self.home, &shelf);
        (fetched.get() > 0 || kept > 0, more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// An app has no command line to say so with.
    #[test]
    fn an_app_opens_after_its_last_comic_was_deleted() {
        let base = std::env::temp_dir().join(format!("ferry-private-{}", std::process::id()));
        let (folder, home) = (base.join("shelf"), base.join("home"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("One.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0").unwrap();
        let mut app = Private::new(folder.clone(), home.clone());
        let works = || Shelf::open(&home, &folder.canonicalize().unwrap()).unwrap().total().unwrap().works;
        app.open("A phone").unwrap();
        assert_eq!(works(), 1);
        fs::remove_file(folder.join("One.png")).unwrap();
        app.open("A phone").unwrap();
        assert_eq!(works(), 0);
        let _ = fs::remove_dir_all(&base);
    }
}
