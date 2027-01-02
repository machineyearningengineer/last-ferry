//! Ferry inside an app. The screens ask for actions directly. Only pictures go through a door, because that's how a
//! screen loads them, and nobody else on the phone knows the way in.
use crate::{
    R,
    actions::{self, Asked},
    coming::{self, Note},
    copy::{Copier, Done, KEEP},
    disk, everywhere, keeping,
    looks::Looks,
    out::{self, Out},
    owner::{self, Pass},
    scan, share,
    shelf::Shelf,
    sign, tls,
};
use serde_json::{Map, Value, json};
use std::{
    cell::Cell,
    net::{SocketAddr, TcpListener, TcpStream},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, PoisonError, Weak},
    thread,
    time::Duration,
};

/// One folder, open in one app.
pub struct Private {
    room: Room,
    door: Option<(SocketAddr, String)>,
    /// Gone once the app has opened another folder. Whoever is still looking through this one stops then.
    open: Arc<()>,
}
impl Private {
    /// Says where the folder's pictures are, like `http://127.0.0.1:5000/a1b2`, and has somebody look at what changed in it.
    /// Nobody waits for that. Ask for `looking` to hear how it's going.
    ///
    /// Do this at the start, after adding files, and whenever the app comes back to the front. A phone shuts the door
    /// while an app sleeps, so this opens another if it has to. `called` is what your other devices show for this one.
    pub fn open(&mut self, called: &str) -> R<String> {
        let Room { folder, home, .. } = &self.room;
        std::fs::create_dir_all(folder)?;
        let (root, key) = (folder.canonicalize()?, disk::key(home)?);
        let shelf = Shelf::open(home, &root)?;
        // Only if it changed, because somebody else may be writing.
        if shelf.own("called")?.as_deref() != Some(called) {
            shelf.set("called", called)?;
        }
        shelf.request_look()?;
        let open = |(at, _): &&(SocketAddr, String)| TcpStream::connect_timeout(at, Duration::from_millis(200)).is_ok();
        let (at, pass) = match self.door.as_ref().filter(open) {
            Some(door) => door,
            None => {
                let pass = owner::fresh()?;
                let door = TcpListener::bind(("127.0.0.1", 0))?;
                let at = door.local_addr()?;
                let (home, private, inside) =
                    (home.clone(), tls::server()?, Pass { secret: pass.clone(), app: true, out: None });
                thread::spawn(move || share::run(shelf, home, key, private, door, inside));
                self.door.insert((at, pass))
            }
        };
        let at = format!("http://{at}/{pass}");
        let (room, open) = (self.room.clone(), Arc::downgrade(&self.open));
        self.room.looks.ask(move || {
            let found = look(&root, &room.home, &open)?;
            room.carry_on();
            if let Err(e) = out::again(&room.out, &root, &room.home, room.carrier()) {
                eprintln!("ferry: {e}");
            }
            Ok(found)
        })?;
        Ok(at)
    }
    /// A folder of comics, and where to keep Ferry's key and index. Nothing happens until [`Private::open`].
    pub fn new(folder: PathBuf, home: PathBuf) -> Private {
        Private {
            room: Room { folder, home, worker: Arc::default(), looks: Arc::default(), out: Arc::default() },
            door: None,
            open: Arc::default(),
        }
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

/// Whether what's fetched costs something, or should be little. An app hears it from its system each time it changes.
pub fn metered(yes: bool) {
    everywhere::meter(yes);
}

/// Reads whatever changed in the folder, and signs it. Says whether anything did.
fn look(root: &Path, home: &Path, open: &Weak<()>) -> R<bool> {
    let still = || if open.strong_count() > 0 { Ok(()) } else { Err("Another folder is open now".into()) };
    let (shelf, key) = (Shelf::open(home, root)?, disk::key(home)?);
    let r = scan::scan_along(&shelf, &|files| still().and_then(|()| sign::early(&shelf, &key, files)))?;
    // One that was stopped may have left some.
    let left = !shelf.unsigned(1)?.is_empty();
    still()?;
    sign::refresh(&shelf, home)?;
    // Only signing identifies a chapter by its pages. The scan has released its turn before any moves.
    if !shelf.to_move()?.is_empty() {
        let moved = crate::gone::settle(&shelf);
        sign::refresh(&shelf, home)?;
        moved?;
    }
    Ok(r.read + r.gone > 0 || left)
}

/// These look through the folder too, or sign it. They wait their turn, or half a chapter could be signed as a whole one.
const AFTER: [&str; 8] = ["copy", "join", "look", "private", "recovery", "remove", "undo", "unpack"];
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
    looks: Arc<Looks>,
    /// The door your other devices come to.
    out: Arc<Out>,
}
impl Room {
    /// Where Ferry keeps its things. On a Mac that's decided here, so an app beside it has to ask.
    pub fn home(&self) -> &Path {
        &self.home
    }
    /// A private window operation, unavailable to shelf guests and agents.
    pub fn checkpoint(&self, raw: &str) -> R<Value> {
        self.shelf()?.window_state(raw)
    }
    /// How long you read for, which only the app's own screens can ask.
    pub fn stats(&self, raw: &str) -> R<Value> {
        self.shelf()?.stats(raw)
    }
    /// Finish an app's local file import. Never file a drop under a different open folder.
    pub fn dropped(&self, folder: &Path, pile: &str, names: &[String]) -> R<()> {
        if folder != self.folder || names.is_empty() || names.len() > 500 {
            return Err("The folder or selection changed".into());
        }
        let id = crate::answers::unhex(pile).and_then(|v| v.try_into().ok()).ok_or("Invalid pile")?;
        self.ask("look", &Map::new())?;
        self.shelf()?.file_drop(&id, names)
    }
    /// Does one action, the same as the command line would. Copying goes on by itself, so nobody waits for it.
    pub fn ask(&self, name: &str, told: &Map<String, Value>) -> R<Value> {
        // Only an app has somebody looking beside it, so this isn't an action.
        if name == "looking" {
            return Ok(self.looks.said());
        }
        let action = actions::find(name).ok_or_else(|| format!("I don't know “{name}”"))?;
        let (copies, mut told) = (matches!(name, "copy" | "resume" | "keep"), told.clone());
        if copies {
            told.insert("later".into(), json!(true));
        }
        // A command line says to leave `ferry share` running. An app opens the door itself, and draws the link.
        let shows = matches!(name, "invite" | "pair" | "community-invite");
        if shows || name == "password" {
            out::open(&self.out, &self.folder.canonicalize()?, &self.home, self.carrier())?;
        }
        let _turn = AFTER.contains(&name).then(|| self.looks.turn());
        // Until it's known what's here, everything on your other devices would look like it's missing.
        if name == "sync" && !self.shelf().and_then(|shelf| shelf.looked()).unwrap_or(true) {
            told.remove("shelves");
        }
        let was = disk::key(&self.home)?;
        let said = action.run(&Asked { folder: &self.folder, home: &self.home, told: &told, say: &|_| {} })?;
        // What waited for a server can go on once it's connected again.
        if copies || name == "connect" {
            self.carry_on();
        }
        let mut data = said.data;
        // An open door keeps the key it was opened with, so it has to be another door from now on.
        let now = disk::key(&self.home)?;
        if (was.public(), was.lock()) != (now.public(), now.lock()) {
            out::close(&self.out, &self.shelf()?)?;
        }
        // What's on this one can be fetched from now on, and that needs a door. Being without a network only puts it off.
        if matches!(name, "join" | "recovery")
            && let Err(e) = out::again(&self.out, &self.folder.canonicalize()?, &self.home, self.carrier())
        {
            eprintln!("ferry: {e}");
        }
        if shows {
            data["code"] = json!(out::drawn(data["link"].as_str().unwrap_or_default())?);
        }
        Ok(data)
    }
    #[cfg(test)]
    pub(crate) fn looks(&self) -> &Arc<Looks> {
        &self.looks
    }
    #[cfg(test)]
    pub(crate) fn copying(&self) -> bool {
        self.worker.now.lock().unwrap_or_else(PoisonError::into_inner).0
    }
    /// The same, for whoever swaps with your other devices. It doesn't keep the door open by itself.
    fn carrier(&self) -> out::Carry {
        let (Room { folder, home, worker, looks, .. }, out) = (self.clone(), Arc::downgrade(&self.out));
        Box::new(move || {
            let Some(out) = out.upgrade() else { return };
            let (folder, home, worker, looks) = (folder.clone(), home.clone(), worker.clone(), looks.clone());
            Room { folder, home, worker, looks, out }.carry_on();
        })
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
    fn shelf(&self) -> R<Shelf> {
        Shelf::open(&self.home, &self.folder.canonicalize()?)
    }
    /// Goes round everybody once. Says whether anything came, and whether there's more to come.
    fn once(&self) -> (bool, bool) {
        let Ok(shelf) = self.shelf() else { return (false, true) };
        // Something may be here already, and only not be known yet. When the look ends it says so.
        if !shelf.looked().unwrap_or(false) {
            return (false, true);
        }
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
        // This one looks and signs for itself.
        let kept = if self.looks.on() { 0 } else { keeping::carry_on(&copier, &new).unwrap_or(0) };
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
        app.room().looks.wait();
        assert_eq!(works(), 1);
        fs::remove_file(folder.join("One.png")).unwrap();
        app.open("A phone").unwrap();
        app.room().looks.wait();
        assert_eq!(works(), 0);
        let _ = fs::remove_dir_all(&base);
    }

    /// Two apps, and nobody types a command. One shows a code, the other takes its link, and then they know each other.
    #[test]
    fn an_app_shows_a_code_and_another_joins_it() {
        let base = std::env::temp_dir().join(format!("ferry-pair-{}", std::process::id()));
        let app = |name: &str| {
            let mut app = Private::new(base.join(name).join("shelf"), base.join(name).join("home"));
            app.open(name).unwrap();
            app.room().looks.wait();
            app
        };
        let (desk, phone) = (app("Desk"), app("Phone"));
        let said = desk.room().ask("pair", &Map::new()).unwrap();
        assert!(said["code"].as_str().unwrap().starts_with("M3 3.5h7M"), "{said}");
        let link = json!({"link": said["link"]});
        let joined = phone.room().ask("join", link.as_object().unwrap()).unwrap();
        assert_eq!(joined["with"], "Desk");
        assert!(phone.room().ask("join", link.as_object().unwrap()).is_err(), "a code works once");
        let met = phone.room().ask("sync", &Map::new()).unwrap();
        assert_eq!((&met["devices"][0]["name"], &met["devices"][0]["why"]), (&json!("Desk"), &Value::Null), "{met}");
        // Its other device comes back to it after the app has been closed.
        drop(desk);
        let _again = app("Desk");
        let met = phone.room().ask("sync", &Map::new()).unwrap();
        assert_eq!(met["devices"][0]["why"], Value::Null, "{met}");
        let _ = fs::remove_dir_all(&base);
    }

    /// An app that shuts out a stolen device goes on with its new key, and the door is opened again with that one.
    #[test]
    fn an_open_door_changes_its_key_with_the_app() {
        let base = std::env::temp_dir().join(format!("ferry-anew-{}", std::process::id()));
        let (folder, home) = (base.join("shelf"), base.join("home"));
        fs::create_dir_all(base.join("cloud")).unwrap();
        let mut app = Private::new(folder, home.clone());
        app.open("Desk").unwrap();
        app.room().looks.wait();
        let ask = |name: &str, told: Value| app.room().ask(name, told.as_object().unwrap()).unwrap();
        ask("sync", json!({"folder": base.join("cloud")}));
        ask("pair", json!({}));
        let door = || app.room().shelf().unwrap().own("door").unwrap().unwrap();
        let (was, lock) = (door(), disk::key(&home).unwrap().lock());
        assert!(!was.is_empty());
        let made = ask("recovery", json!({"make": true, "stolen": true}));
        assert_eq!((disk::key(&home).unwrap().lock(), door()), (lock, was), "nothing yet");
        let sure = ask("recovery", json!({"code": made["code"]}));
        assert_eq!((&sure["key"], disk::key(&home).unwrap().lock()), (&json!(true), lock + 1));
        // The link ended with what the devices shared, so nobody needs a door until the next one.
        assert!(door().is_empty());
        let link = ask("pair", json!({}))["link"].clone();
        let mut phone = Private::new(base.join("phone"), base.join("phone-home"));
        phone.open("Phone").unwrap();
        phone.room().looks.wait();
        let joined = phone.room().ask("join", json!({"link": link}).as_object().unwrap()).unwrap();
        assert_eq!(joined["with"], "Desk");
        let _ = fs::remove_dir_all(&base);
    }
}
