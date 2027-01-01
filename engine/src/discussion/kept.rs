//! What's here in a community, without the words: who said it, where, and what it answers. Checking every signature again
//! for each message that arrives would take seconds, so what was checked is written down beside them.
use super::{
    ADMISSION, BTreeMap, CANDIDATES, Folder, History, PathBuf, Print, PublicKey, R, data, fs, managed::Message,
};
use ferry_discussion::Policy;
use std::{collections::btree_map::Values, io::Write};

/// What one member can say and vote for in one chapter, so it takes many people to fill it.
pub(super) const SHARE: usize = 256;
/// What one member can say and vote for in all.
const EACH: usize = 4096;
/// How much of a community can come from other people. What's left is for taking things back.
const ROOM: usize = CANDIDATES - ADMISSION;
const LIST: &str = "kept.txt";

pub(crate) struct Kept {
    all: BTreeMap<Print, (Message, PathBuf)>,
    policy: Policy,
}
fn line(m: &Message) -> String {
    let (what, of) =
        m.answers.map_or(("says", "-".into()), |of| (if m.retracts { "retract" } else { "vote" }, of.to_string()));
    format!("\n{} {} {} {} {what} {of}\n", m.id, m.release, m.by, m.number)
}
/// A line that was only half written is no line, and its message is read again.
fn read(line: &str) -> Option<(Print, Message)> {
    let [id, release, by, number, what, of] = *line.split(' ').collect::<Vec<_>>() else { return None };
    let id = Print::read(id)?;
    let answers = match what {
        "says" if of == "-" => None,
        "vote" | "retract" => Some(Print::read(of)?),
        _ => return None,
    };
    let (release, by) = (Print::read(release)?, PublicKey::read(by)?);
    Some((id, Message { id, by, number: number.parse().ok()?, retracts: what == "retract", answers, release }))
}
impl Kept {
    pub(crate) fn has(&self, id: Print) -> bool {
        self.all.contains_key(&id)
    }
    pub(crate) fn all(&self) -> Values<'_, Print, (Message, PathBuf)> {
        self.all.values()
    }
    /// Whether this is worth sending to somebody: nobody who was banned wrote it, or what it answers.
    pub(crate) fn counts(&self, m: &Message) -> bool {
        let fine = |m: &Message| !self.policy.banned(m.by);
        fine(m) && m.answers.is_none_or(|of| self.all.get(&of).is_some_and(|(of, _)| fine(of)))
    }
    /// Whether this writer may say something new just now.
    pub(crate) fn hears(&self, by: PublicKey) -> R<()> {
        Ok(self.policy.check_post(by)?)
    }
    /// Whether there's room for this, and it answers something that's here. Somebody who was banned takes up none.
    pub(crate) fn admits(&self, m: &Message, group: PublicKey) -> R<()> {
        if let Some(of) = m.answers {
            let found = self.all.get(&of).filter(|(of, _)| of.answers.is_none() && of.release == m.release);
            if found.is_none_or(|(of, _)| (of.by == m.by) != m.retracts) {
                return Err("what it answers isn't here".into());
            }
            if self.all().any(|(other, _)| (other.answers, other.by, other.retracts) == (m.answers, m.by, m.retracts)) {
                return Err("they've done that already".into());
            }
        }
        let (mut every, mut chapter, mut theirs, mut share, mut files) = (0, 0, 0, 0, 0);
        for (other, _) in self.all() {
            let here = other.release == m.release;
            files += usize::from(here);
            if self.policy.banned(other.by) {
                continue;
            }
            every += 1;
            if !other.retracts {
                chapter += usize::from(here);
                theirs += usize::from(other.by == m.by);
                share += usize::from(here && other.by == m.by);
            }
        }
        // A ban makes room, but the files stay, and reading them has to have an end.
        if every >= if m.retracts { CANDIDATES } else { ROOM }
            || self.all.len() >= 2 * CANDIDATES
            || files >= CANDIDATES
        {
            return Err("This community is full".into());
        }
        if m.retracts || m.by == group {
            return Ok(());
        }
        if chapter >= ADMISSION {
            return Err("This chapter has reached its 4,096 message limit".into());
        }
        if share >= SHARE || theirs >= EACH {
            return Err("they've said as much as one member can".into());
        }
        Ok(())
    }
    pub(crate) fn add(&mut self, m: Message, at: PathBuf) {
        self.all.insert(m.id, (m, at));
    }
}
impl Folder {
    pub(crate) fn kept(&self) -> R<Kept> {
        let at = self.dir.join(LIST);
        let known = fs::read_to_string(&at).unwrap_or_default();
        let mut known: BTreeMap<_, _> = known.lines().filter_map(read).collect();
        let (mut all, mut new) = (BTreeMap::new(), String::new());
        for (release, path) in
            self.files(None)?.into_iter().flat_map(|(r, paths)| paths.into_iter().map(move |p| (r, p)))
        {
            let name = path.file_stem().and_then(|name| name.to_str()).and_then(|name| name.split_once('-'));
            let Some(id) = name.and_then(|(_, id)| Print::read(id)) else { continue };
            let right = |m: &Message| m.id == id && m.release == release;
            let message = known.remove(&id).filter(right).or_else(|| {
                let m = Message::read(&data(&path).ok()?, self.group).filter(right)?;
                new.push_str(&line(&m));
                Some(m)
            });
            if let Some(m) = message {
                all.insert(id, (m, path));
            }
        }
        if !new.is_empty() {
            self.remember(&new)?;
        }
        Ok(Kept { all, policy: History::read(self)?.policy })
    }
    fn remember(&self, lines: &str) -> R<()> {
        let mut list = fs::OpenOptions::new().append(true).create(true).open(self.dir.join(LIST))?;
        Ok(list.write_all(lines.as_bytes())?)
    }
    /// Writes down a message that's been checked and has room.
    pub(crate) fn store(&self, m: &Message, raw: &[u8]) -> R<PathBuf> {
        let at = self.dir.join(format!("{}-{}.comment", m.release, m.id));
        crate::disk::secret(&at, raw)?;
        self.remember(&line(m))?;
        Ok(at)
    }
}
