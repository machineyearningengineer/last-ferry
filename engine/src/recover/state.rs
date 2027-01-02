//! What a device remembers about its recovery code, and about older ones that may still open something.
use super::{Deserialize, FILE, Path, PathBuf, R, Serialize, disk, fs, kept};

/// What this device remembers about a code. Never the code, or anything that opens what it opens.
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Made {
    pub(super) id: String,
    /// The folder its copy is in.
    pub(super) at: PathBuf,
    /// When, in seconds.
    pub(super) made: u64,
    /// Whether the spare code is in the copy. Then it's nowhere else.
    pub(super) spare: bool,
    /// Whether a device that's gone may still have the spare code too.
    pub(super) left: bool,
    /// What the copy gets back, so it's known when that's no longer how things are.
    pub(super) ours: String,
    pub(super) key: String,
}
/// A code that was shown, but may not be written down yet. The one before it works until this is sure.
#[derive(Serialize, Deserialize)]
pub(super) struct Next {
    pub(super) made: Made,
    /// What to change once it's sure: what your devices share and the key, from and to. They're only different after a theft.
    pub(super) ours: (String, String),
    pub(super) key: (String, String),
    /// It was typed back. From here on it's finished, whatever stops us.
    pub(super) sure: bool,
}
#[derive(Serialize, Deserialize, Default)]
pub(super) struct State {
    pub(super) now: Option<Made>,
    pub(super) next: Option<Next>,
    /// The folder we got a name back from, until what you've read has arrived in it too.
    #[serde(default)]
    pub(super) late: Option<PathBuf>,
    /// Older copies that may still open something, because we couldn't take them away yet: the folder and the name of each.
    #[serde(default)]
    pub(super) older: Vec<(PathBuf, String)>,
    /// What your devices shared before one was shut out, by name. A code from back then is never a way to join it again.
    #[serde(default)]
    pub(super) shut: Vec<String>,
}
impl State {
    pub(super) fn load(home: &Path) -> R<State> {
        match fs::read(home.join(FILE)) {
            Ok(raw) => serde_json::from_slice(&raw).map_err(|_| {
                format!("What Ferry remembers about your recovery code is damaged. Check {}", home.join(FILE).display())
                    .into()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub(super) fn save(&self, home: &Path) -> R<()> {
        disk::secret(&home.join(FILE), &serde_json::to_vec(self)?)
    }
    /// The code that counts. One that was typed back does, even if what follows from it isn't finished.
    pub(super) fn live(&self) -> Option<&Made> {
        self.next.as_ref().filter(|next| next.sure).map(|next| &next.made).or(self.now.as_ref())
    }
    /// One that was shown, and can still be typed back.
    pub(super) fn waiting(&self) -> Option<&Made> {
        let next = self.next.as_ref().filter(|next| !next.sure);
        next.map(|next| &next.made).filter(|made| kept::there(&made.at, &made.id))
    }
    /// Drops a code nobody typed back.
    pub(super) fn drop_next(&mut self) {
        if let Some(Made { at, id, .. }) = self.next.take().map(|next| next.made)
            && !kept::forget(&at, &id)
        {
            self.older.push((at, id));
        }
    }
    /// Follows a folder that was moved or renamed, once you've said where your devices leave notes now.
    pub(super) fn follow(&mut self, notes: Option<&Path>) {
        let all = self.now.iter_mut().chain(self.next.as_mut().map(|next| &mut next.made));
        for made in all.filter(|made| !kept::there(&made.at, &made.id)) {
            if let Some(at) = notes.filter(|at| kept::there(at, &made.id)) {
                made.at = at.into();
            }
        }
    }
    /// Takes away the older copies that can be reached now, in the folder they were in or the one your notes are in. Says
    /// whether that changed anything.
    pub(super) fn retire(&mut self, notes: Option<&Path>) -> bool {
        let before = self.older.len();
        self.older.retain(|(at, id)| {
            let moved = notes.filter(|notes| *notes != at && kept::there(notes, id));
            let (here, there) = (kept::retired(at, id), moved.map(|notes| kept::retired(notes, id)));
            // A folder that moved isn't where it was. One that was copied is in both places.
            let gone = if at.is_dir() { here && there != Some(false) } else { there == Some(true) };
            !gone
        });
        self.older.len() != before
    }
}
