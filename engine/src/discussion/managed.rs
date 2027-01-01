//! The talk of a community Ferry looks after itself, in its private data. Everything that arrives here came from somebody
//! else, so each file is checked first and its name is always worked out again.
use super::{
    ADMISSION, BTreeMap, CANDIDATES, Comment, Folder, History, Path, PathBuf, Print, PublicKey, R, Response, Thread,
    data, disk, fs, govern, json,
};
use crate::community;
use ferry_core::{
    SecretKey,
    list::{self, List},
};
use ferry_discussion::Decision;
use serde_json::Value;

/// The most one message and the words beside it can take.
pub(crate) const MOST: u64 = if Comment::MOST > Decision::MOST { Comment::MOST } else { Decision::MOST } + HINT as u64;
/// What a message is about, in words: the series and the chapter. Nobody signs it, so it only ever goes beside one message.
const HINT: usize = 1 << 10;
/// The most messages a community can hold.
pub(crate) const ALL: usize = CANDIDATES;
/// How much of a community can come from other people. What's left is for taking things back.
const ROOM: usize = CANDIDATES - ADMISSION;

/// A comment, a vote or a retraction that's signed by whoever it says.
pub(crate) struct Message {
    pub(crate) id: Print,
    pub(crate) by: PublicKey,
    pub(crate) number: u64,
    pub(crate) retracts: bool,
    release: Print,
}
impl Message {
    pub(crate) fn read(raw: &[u8], group: PublicKey) -> Option<Message> {
        let (to, message) = if let Ok(p) = list::open_claimed::<Comment>(raw) {
            (p.to, Message { id: p.id().ok()?, by: p.by, number: p.number, retracts: false, release: p.about })
        } else {
            let r = list::open_claimed::<Response>(raw).ok()?;
            let id = Print::of(&serde_json::to_vec(&r).ok()?);
            let retracts = r.action == "retract";
            (r.to, Message { id, by: r.by, number: r.number, retracts, release: r.about })
        };
        (to == group).then_some(message)
    }
}
/// The words beside a message and the message, from what was sent.
pub(crate) fn open(sent: &[u8]) -> Option<(Value, &[u8])> {
    let end = sent.iter().take(HINT).position(|b| *b == b'\n')?;
    let (hint, raw) = (sent.get(..end)?, sent.get(end + 1..)?);
    let hint: Value = serde_json::from_slice(hint).ok()?;
    let words = |of: &str| hint[of].as_str().and_then(community::called);
    Some((json!({ "series": words("series"), "label": words("label") }), raw))
}
fn close(hint: &Value, raw: &[u8]) -> Vec<u8> {
    [hint.to_string().as_bytes(), b"\n", raw].concat()
}

impl Folder {
    /// The folder Ferry made for a community. Nobody chooses it, so it can be inside the private data.
    pub(crate) fn managed(home: &Path, group: PublicKey) -> R<Self> {
        let row = community::find(home, group)?;
        let home = home.canonicalize()?;
        let dir = community::dir(&home, group).join("talk");
        disk::make(&dir)?;
        Ok(Self { group, dir, identity: govern::identity(&home, group)?, row: Some(row) })
    }
    /// A place for the talk of a community that isn't on the list yet.
    pub(crate) fn start(home: &Path) -> R<PublicKey> {
        let mut local = [0; 32];
        getrandom::fill(&mut local).map_err(|_| "couldn't make a key")?;
        // The key is kept under a name nobody typed, so two communities with one name never share it.
        let group = govern::own(home, Print::from_bytes(local))?;
        let dir = community::dir(home, group).join("talk");
        disk::make(&dir)?;
        let f = Self { group, dir, identity: govern::identity(home, group)?, row: None };
        History::read(&f)?.lively(&f)?;
        Ok(group)
    }
    /// Whether somebody else started this community.
    pub(crate) fn joined(&self) -> bool {
        self.row.as_ref().is_some_and(|row| row["mine"] != true)
    }
    /// Nothing can be added once it's over.
    pub(crate) fn open_still(&self) -> R<()> {
        match &self.row {
            Some(row) if row["ended"] == true || row["state"] == "ended" => {
                Err("This community has ended. You can still read what was said".into())
            }
            _ => Ok(()),
        }
    }
    /// Every message here, by its id.
    pub(crate) fn messages(&self) -> R<BTreeMap<Print, PathBuf>> {
        let id = |path: &PathBuf| Print::read(path.file_stem()?.to_str()?.split_once('-')?.1);
        let all = self.files(None)?.into_values().flatten();
        Ok(all.filter_map(|path| Some((id(&path)?, path))).collect())
    }
    /// Every decision that counts, in order.
    pub(crate) fn decisions(&self) -> R<Vec<(Print, PathBuf)>> {
        History::read(self)?.files(self)
    }
    /// A file from here, with what it's about beside it.
    pub(crate) fn wrapped(path: &Path) -> R<Vec<u8>> {
        let hint = fs::read(path.with_extension("about")).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
        let raw = if path.extension().is_some_and(|end| end == "decision") { fs::read(path)? } else { data(path)? };
        Ok(close(&hint.unwrap_or_else(|| json!({})), &raw))
    }
    /// What a message is about, in words, as its writer's Ferry said it.
    pub(crate) fn hint(&self, release: Print, id: Print) -> Value {
        let raw = self.row.as_ref().and_then(|_| fs::read(self.dir.join(format!("{release}-{id}.about"))).ok());
        raw.and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
    }
    pub(crate) fn note(&self, release: Print, id: Print, hint: &Value) -> R<()> {
        disk::secret(&self.dir.join(format!("{release}-{id}.about")), hint.to_string().as_bytes())
    }
    /// Keeps a message somebody sent, if there's room.
    pub(crate) fn keep(&self, m: &Message, hint: &Value, raw: &[u8]) -> R<()> {
        let files = self.files(None)?;
        let all: usize = files.values().map(Vec::len).sum();
        let here = files.get(&m.release).map_or(0, Vec::len);
        if all >= if m.retracts { CANDIDATES } else { ROOM } {
            return Err("This community is full".into());
        }
        if !m.retracts && here >= ADMISSION {
            let t = Thread::load(self, m.release, files.get(&m.release).cloned().unwrap_or_default())?;
            if t.posts.len() + t.votes.len() >= ADMISSION {
                return Err("This chapter has reached its 4,096 message limit".into());
            }
        }
        self.note(m.release, m.id, hint)?;
        disk::secret(&self.dir.join(format!("{}-{}.comment", m.release, m.id)), raw)
    }
    /// Keeps the decisions that come next, in order. It stops at the first that doesn't follow.
    pub(crate) fn follow(&self, some: &[Vec<u8>]) -> R<()> {
        let mut h = History::read(self)?;
        some.iter().try_for_each(|raw| h.take(self, raw))
    }
    pub(crate) fn community(&self) -> PublicKey {
        self.group
    }
    /// What signs for you here. In a community you started it's the community's own key.
    pub(crate) fn key(&self) -> R<SecretKey> {
        disk::make(&self.identity)?;
        disk::key(&self.identity)
    }
    /// What will sign for you in a community you aren't in yet. It's another key in each one.
    pub(crate) fn writer(home: &Path, group: PublicKey) -> R<SecretKey> {
        let at = govern::identity(home, group)?;
        disk::make(&at)?;
        disk::key(&at)
    }
    /// Whether this writer may say something new just now.
    pub(crate) fn hears(&self, by: PublicKey) -> R<()> {
        Ok(History::read(self)?.policy.check_post(by)?)
    }
    pub(crate) fn banned(&self, by: PublicKey) -> R<bool> {
        Ok(History::read(self)?.policy.banned(by))
    }
    pub(crate) fn ban(&self, by: PublicKey) -> R<()> {
        let mut h = History::read(self)?;
        if h.policy.banned(by) { Ok(()) } else { h.decide(self, "ban", by) }
    }

    fn waiting_at(&self, id: Print) -> PathBuf {
        self.dir.join(format!("{id}.waiting"))
    }
    /// Remembers whether the host has one of your messages.
    pub(crate) fn waits(&self, id: Print, yes: bool) -> R<()> {
        let at = self.waiting_at(id);
        match (yes, at.try_exists()?) {
            (true, false) => disk::secret(&at, b""),
            (false, true) => Ok(fs::remove_file(at)?),
            _ => Ok(()),
        }
    }
    pub(crate) fn is_waiting(&self, id: Print) -> bool {
        self.joined() && self.waiting_at(id).exists()
    }
    pub(crate) fn waiting(&self) -> R<usize> {
        if !self.joined() {
            return Ok(0);
        }
        Ok(self.messages()?.into_keys().filter(|id| self.is_waiting(*id)).count())
    }
}
