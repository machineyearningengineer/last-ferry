//! Ferry inside an app. The screens ask for actions directly. Only pictures go through a door, because that's how a
//! screen loads them, and nobody else on the phone knows the way in.
use crate::{
    R,
    actions::{self, Asked},
    disk,
    scan::{self, Look},
    share,
    shelf::Shelf,
};
use serde_json::{Map, Value};
use std::{
    net::{SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    thread,
    time::Duration,
};

/// One folder, open in one app.
pub struct Private {
    folder: PathBuf,
    home: PathBuf,
    door: Option<(SocketAddr, String)>,
}
impl Private {
    /// Looks at what changed in the folder, and says where its pictures are, like `http://127.0.0.1:5000/a1b2`.
    ///
    /// Do this at the start, after adding files, and whenever the app comes back to the front. A phone shuts the door
    /// while an app sleeps, so this opens another if it has to.
    pub fn open(&mut self) -> R<String> {
        std::fs::create_dir_all(&self.folder)?;
        let shelf = Shelf::open(&self.home, &self.folder.canonicalize()?)?;
        scan::scan(&shelf, Look::New, None)?;
        let (key, name) = (disk::key(&self.home)?, shelf.own("name")?);
        share::publish(&shelf, &key, name.as_deref().unwrap_or("My shelf"))?;
        let open = |(at, _): &&(SocketAddr, String)| TcpStream::connect_timeout(at, Duration::from_millis(200)).is_ok();
        let (at, pass) = match self.door.as_ref().filter(open) {
            Some(door) => door,
            None => {
                let mut secret = [0; 16];
                getrandom::fill(&mut secret).map_err(|_| "couldn't make a pass")?;
                let pass: String = secret.iter().map(|b| format!("{b:02x}")).collect();
                let door = TcpListener::bind(("127.0.0.1", 0))?;
                let at = door.local_addr()?;
                let (home, by, inside) = (self.home.clone(), key.public(), Some(pass.clone()));
                thread::spawn(move || share::run(shelf, home, by, door, inside));
                self.door.insert((at, pass))
            }
        };
        Ok(format!("http://{at}/{pass}"))
    }
    /// A folder of comics, and where to keep Ferry's key and index. Nothing happens until [`Private::open`].
    pub fn new(folder: PathBuf, home: PathBuf) -> Private {
        Private { folder, home, door: None }
    }
}

/// Does one action in a folder, the same as the command line would.
pub fn ask(folder: &std::path::Path, home: &std::path::Path, name: &str, told: &Map<String, Value>) -> R<Value> {
    let action = actions::find(name).ok_or_else(|| format!("I don't know “{name}”"))?;
    Ok(action.run(&Asked { folder, home, told, say: &|_| {} })?.data)
}
