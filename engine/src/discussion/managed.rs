//! The talk of a community Ferry looks after itself, in its private data. Everything that arrives here came from somebody
//! else, so each file is checked first and its name is always worked out again.
use super::{
    BTreeMap, CANDIDATES, Comment, Folder, History, Path, PathBuf, Print, PublicKey, R, Refused, Response, aside, disk,
    fs, govern, json, sequence, straight,
};
use crate::{action::Asked, answers::now, community};
use ferry_core::{
    SecretKey,
    list::{self, List},
};
use ferry_discussion::{Decision, Note, Policy};
use serde_json::Value;
use std::time::{Instant, SystemTime};

/// The most one message and the words beside it can take.
pub(crate) const MOST: u64 = if Comment::MOST > Decision::MOST { Comment::MOST } else { Decision::MOST } + HINT as u64;
/// What a message is about, in words: the series and the chapter. Nobody signs it, so it only ever goes beside one message.
const HINT: usize = 1 << 10;
const HOUR: u64 = 60 * 60;
/// Somebody who has to wait their turn is soon allowed again.
const SOON: u64 = 5 * 60;
/// The most messages a community can hold.
pub(crate) const ALL: usize = CANDIDATES;

/// A comment, a vote or a retraction that's signed by whoever it says.
#[derive(Clone, Copy)]
pub(crate) struct Message {
    pub(crate) id: Print,
    pub(crate) by: PublicKey,
    pub(crate) number: u64,
    pub(crate) retracts: bool,
    /// The comment that a vote or a retraction is about.
    pub(crate) answers: Option<Print>,
    pub(crate) release: Print,
}
impl Message {
    pub(crate) fn read(raw: &[u8], group: PublicKey) -> Option<Message> {
        let (to, message) = if let Ok(p) = list::open_claimed::<Comment>(raw) {
            let id = p.id().ok()?;
            (p.to, Message { id, by: p.by, number: p.number, retracts: false, answers: None, release: p.about })
        } else {
            let r = list::open_claimed::<Response>(raw).ok()?;
            let id = Print::of(&serde_json::to_vec(&r).ok()?);
            let retracts = r.action == "retract";
            let answers = Some(r.comment);
            (r.to, Message { id, by: r.by, number: r.number, retracts, answers, release: r.about })
        };
        (to == group).then_some(message)
    }
}
fn split(sent: &[u8]) -> Option<(Value, &[u8])> {
    let end = sent.iter().take(HINT).position(|b| *b == b'\n')?;
    let (hint, raw) = (sent.get(..end)?, sent.get(end + 1..)?);
    Some((serde_json::from_slice(hint).ok()?, raw))
}
/// When something was decided and why, and the decision, from what was sent.
pub(super) fn decided(sent: &[u8]) -> Option<(Value, &[u8])> {
    split(sent).map(|(hint, raw)| (reasons(&hint), raw))
}
/// When something was decided and why, as whoever keeps the community says it.
pub(crate) fn reasons(said: &Value) -> Value {
    let why = said["why"].as_str().map(|why| straight(why).trim().chars().take(200).collect::<String>());
    json!({ "when": said["when"].as_u64(), "why": why.filter(|why| !why.is_empty()) })
}
/// The words beside a message and the message, from what was sent.
pub(crate) fn open(sent: &[u8]) -> Option<(Value, &[u8])> {
    let (hint, raw) = split(sent)?;
    let words = |of: &str| hint[of].as_str().and_then(community::called);
    Some((json!({ "series": words("series"), "label": words("label") }), raw))
}
fn close(hint: &Value, raw: &[u8]) -> Vec<u8> {
    // The message matters more than the words beside it.
    let hint = Some(hint.to_string()).filter(|hint| hint.len() < HINT).unwrap_or_else(|| "{}".into());
    [hint.as_bytes(), b"\n", raw].concat()
}
impl Refused {
    /// Whether to ask again: something changed there, or it's been a while.
    pub(crate) fn again(&self, changed: bool, when: Option<u64>) -> bool {
        let wait = if self.0 == "slow" { SOON } else { HOUR };
        self.passes() && (changed || now().abs_diff(when.unwrap_or(0)) >= wait)
    }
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
            Some(row) if row["removed"].is_object() => {
                Err("You were removed from this community. You can still read what was said".into())
            }
            Some(row) if row["ended"] == true || row["state"] == "ended" => {
                Err("This community has ended. You can still read what was said".into())
            }
            _ => Ok(()),
        }
    }
    /// When a message got here. In a folder of your own, a copy made later says when it was copied, so that says nothing.
    pub(super) fn came(&self, release: Print, id: Print) -> Option<SystemTime> {
        self.row.as_ref()?;
        fs::metadata(self.dir.join(format!("{release}-{id}.comment"))).ok()?.modified().ok()
    }
    /// Every message here, by its id. What you said yourself counts as soon as you're let back in, though it may not all
    /// have moved yet.
    pub(crate) fn messages(&self) -> R<BTreeMap<Print, PathBuf>> {
        let id = |path: &PathBuf| Print::read(path.file_stem()?.to_str()?.split_once('-')?.1);
        let mine = if self.joined() { self.own_aside()? } else { vec![] };
        let mine = if mine.is_empty() || self.banned(self.key()?.public())? { vec![] } else { mine };
        let all = self.here(|_| true)?.into_values().flatten().chain(mine.into_iter().map(|(_, path)| path));
        Ok(all.filter_map(|path| Some((id(&path)?, path))).collect())
    }
    /// Every decision that counts, in order.
    pub(crate) fn decisions(&self) -> R<Vec<(Print, PathBuf)>> {
        History::read(self)?.files(self)
    }
    /// A file from here, with what it's about beside it.
    pub(crate) fn wrapped(path: &Path) -> R<Vec<u8>> {
        let hint =
            fs::read(aside::usual(path).with_extension("about")).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
        let raw =
            if path.extension().is_some_and(|end| end == "decision") { fs::read(path)? } else { aside::raw(path)? };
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
    /// Keeps the decisions that come next, in order. It stops at the first that doesn't follow, and when time's up, after
    /// one more than there was before.
    pub(crate) fn follow(&self, some: &[Vec<u8>], until: Instant) -> R<()> {
        let mut h = History::read(self)?;
        for (n, sent) in some.iter().enumerate() {
            if n > 0 && Instant::now() >= until {
                return Err("there was no time left for every decision".into());
            }
            h.take(self, sent)?;
        }
        Ok(())
    }
    /// The last decision here, to see whether there's been another.
    pub(crate) fn latest(&self) -> R<Option<String>> {
        match fs::read_to_string(self.identity.join("latest-decision")) {
            Ok(last) => Ok(Some(last)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    /// One message at a time goes in, so two can't both take the last place. Taken before the decisions are read.
    pub(crate) fn turn(&self) -> R<fs::File> {
        disk::turn(&self.dir, "keep")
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
    pub(crate) fn banned(&self, by: PublicKey) -> R<bool> {
        Ok(History::read(self)?.policy.banned(by))
    }
    pub(crate) fn ban(&self, by: PublicKey, why: Option<String>) -> R<()> {
        if self.banned(by)? { Ok(()) } else { self.ban_again(by, why) }
    }
    /// A decision of its own, also when they're banned already. Taking back the one before leaves this one.
    pub(crate) fn ban_again(&self, by: PublicKey, why: Option<String>) -> R<()> {
        History::read(self)?.decide(self, "ban", by.to_string(), why)
    }
    pub(crate) fn pace(&self, slow: bool, pause: bool, why: Option<String>) -> R<()> {
        History::read(self)?.pace(self, slow, pause, why)
    }
    /// Every decision that counts, in order, and where that leaves things.
    pub(crate) fn record(&self) -> R<(Vec<(Print, Decision)>, Policy)> {
        let h = History::read(self)?;
        let policy = h.policy.clone();
        Ok((h.into_all()?, policy))
    }
    /// When something was decided here and why. Nobody signs that in a community Ferry looks after, so a Ferry from before
    /// there were reasons still reads the decision.
    pub(crate) fn reasons(&self, id: Print, d: &Decision) -> Value {
        let beside = self.row.as_ref().and_then(|_| fs::read(govern::beside(self, id)).ok());
        let said = beside.and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        let mut said = reasons(&said);
        if d.why.is_some() {
            said["why"] = json!(d.why);
        }
        said
    }
    /// The words of a comment that's here.
    pub(crate) fn words(path: &Path) -> Option<Comment> {
        list::open_claimed(&aside::raw(path).ok()?).ok()
    }
    /// Signs something only whoever keeps the community reads, and gives back its id. It has numbers of its own, because
    /// everybody can read those on comments, and one that's missing would tell them who reported something.
    pub(crate) fn ask(&self, action: &str, of: Print, say: &str) -> R<(Print, Vec<u8>)> {
        let key = self.key()?;
        let (_lock, number) = sequence(&self.identity, "note-number")?;
        let note = Note { by: key.public(), to: self.group, number, action: action.into(), of, say: say.into() };
        let raw = list::seal(&note, &key)?;
        disk::secret(&self.identity.join("note-number"), number.to_string().as_bytes())?;
        Ok((Print::of(&serde_json::to_vec(&note)?), raw))
    }

    fn waiting_at(&self, id: Print) -> PathBuf {
        self.dir.join(format!("{id}.waiting"))
    }
    /// What goes beside a message in a community: what it's about, for people without that copy, and that it hasn't been
    /// sent.
    pub(super) fn beside(&self, a: &Asked, release: Print, id: Print, takes_back: Option<Print>) -> R<()> {
        if self.row.is_none() {
            return Ok(());
        }
        if let Some(work) = a.shelf()?.work_of(&release)? {
            let (series, label) = (work.series.as_ref().unwrap_or(&work.title), &work.label);
            self.note(release, id, &json!({ "series": community::called(series), "label": community::called(label) }))?;
        }
        // Taking back what they never heard has nothing to wait for.
        self.waits(id, self.joined() && !takes_back.is_some_and(|comment| self.is_waiting(comment)))
    }
    fn back_at(&self, comment: Print) -> PathBuf {
        self.dir.join(format!("{comment}.back"))
    }
    /// Once it's taken back, a comment is never sent, even by a swap that's going on. Written after what takes it back, so
    /// stopping in between never loses the comment.
    pub(super) fn back(&self, comment: Print, by: &str) -> R<()> {
        if self.joined() { disk::secret(&self.back_at(comment), by.as_bytes()) } else { Ok(()) }
    }
    pub(crate) fn taken_back(&self, release: Print, comment: Print) -> bool {
        let by = fs::read_to_string(self.back_at(comment)).ok().and_then(|by| Print::read(&by));
        by.is_some_and(|by| {
            // It may be on its way back from there.
            let (name, me) = (format!("{release}-{by}.comment"), self.key());
            me.is_ok_and(|me| self.aside(me.public()).join(&name).exists()) || self.dir.join(&name).exists()
        })
    }
    /// Remembers why the host didn't keep one of your messages, when that was, and the last decision there then.
    pub(crate) fn refuse(&self, id: Print, why: &Refused, last: &str) -> R<()> {
        let said = json!({ "no": why.0, "when": now(), "last": last });
        disk::secret(&self.waiting_at(id), said.to_string().as_bytes())
    }
    /// Why the host didn't keep it, and whether it's worth asking again: something changed there, or an hour went by.
    pub(crate) fn refused(&self, id: Print, last: &str) -> Option<(Refused, bool)> {
        let said: Value = serde_json::from_slice(&fs::read(self.waiting_at(id)).ok()?).ok()?;
        let why = Refused::read(said["no"].as_str()?);
        let again = why.again(said["last"] != last, said["when"].as_u64());
        Some((why, again))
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
    /// How many of yours the host hasn't heard yet, and how many it didn't keep. What you've taken back is neither.
    pub(crate) fn waiting(&self) -> R<(usize, usize)> {
        if !self.joined() {
            return Ok((0, 0));
        }
        let back = |id, path: &Path| {
            let release = path.file_name().and_then(|name| Print::read(name.to_str()?.split_once('-')?.0));
            release.is_some_and(|release| self.taken_back(release, id))
        };
        let all = self.messages()?.into_iter().filter(|(id, path)| self.is_waiting(*id) && !back(*id, path));
        let all = all.map(|(id, _)| id);
        let (refused, waiting): (Vec<_>, Vec<_>) =
            all.partition(|id| self.refused(*id, "").is_some_and(|(why, _)| why.0 != "slow"));
        Ok((waiting.len(), refused.len()))
    }
}
