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
    /// Drops a code nobody typed back.
    pub(super) fn drop_next(&mut self) {
        if let Some(next) = self.next.take() {
            kept::forget(&next.made.at, &next.made.id);
        }
    }
}
