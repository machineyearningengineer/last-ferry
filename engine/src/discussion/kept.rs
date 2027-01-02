//! What's here in a community, without the words: who said it, where, and what it answers. Checking every signature again
//! for each message that arrives would take seconds, so what was checked is written down beside them.
use super::{
    ADMISSION, BTreeMap, BTreeSet, CANDIDATES, Folder, History, Path, PathBuf, Print, PublicKey, R, data, disk, fs,
    managed::{self, Message},
};
use ferry_discussion::Policy;
use std::{collections::btree_map::Values, io::Write, time::UNIX_EPOCH};

/// What one member can say and vote for in one chapter, so it takes many people to fill it.
pub(super) const SHARE: usize = 256;
/// What one member can say and vote for in all.
const EACH: usize = 4096;
/// The most there can ever be, with what banned writers said, so nobody can fill a disk.
const TOTAL: usize = 2 * CANDIDATES;
const LIST: &str = "kept.txt";
const PASSED: &str = "passed ";

/// Why a message wasn't kept, in one word that one Ferry can tell another. Each shows words of its own for it.
#[derive(Debug)]
pub(crate) struct Refused(pub(crate) &'static str);
/// Each reason, whether it may pass, and the words for whoever wrote it.
const WHY: [(&str, bool, &str); 12] = [
    ("off", true, "Comments are off in this community just now"),
    ("paused", true, "New people can't comment in this community just now"),
    ("full", true, "This community is full, so nothing more can be added"),
    ("chapter", true, "This chapter is full, so nothing more can be added"),
    ("share", true, "You've said as much as one member can in this chapter"),
    ("most", true, "You've said as much as one member can in this community"),
    ("removed", true, "You can't write in this community any more"),
    ("aside", true, "What this answers is hidden just now"),
    ("gone", false, "What this answers isn't there any more"),
    ("twice", false, "You've done that already"),
    ("wrong", false, "Their Ferry couldn't read this"),
    ("other", true, "The Ferry that keeps this community didn't take this"),
];
impl Refused {
    /// From somebody else's word. One we don't know says only that it wasn't kept.
    pub(crate) fn read(word: &str) -> Self {
        Self(WHY.iter().find(|(why, ..)| *why == word).map_or("other", |(why, ..)| why))
    }
    /// Whether trying again could ever help.
    pub(crate) fn passes(&self) -> bool {
        WHY.iter().any(|(why, passes, _)| *why == self.0 && *passes)
    }
    /// Whether everything else they'd say now gets the same answer.
    pub(crate) fn stops(&self) -> bool {
        matches!(self.0, "off" | "paused" | "full" | "most" | "removed")
    }
}
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(WHY.iter().find(|(why, ..)| *why == self.0).map_or("It wasn't kept", |(.., words)| words))
    }
}
impl std::error::Error for Refused {}

pub(crate) struct Kept {
    all: BTreeMap<Print, (Message, PathBuf)>,
    /// What somebody who was banned said, who that is, and the chapter.
    aside: BTreeMap<Print, (PublicKey, Print, PathBuf)>,
    /// What we fetched and didn't keep, because whoever said it was banned. Once they're let back in, it's fetched after all.
    passed: BTreeMap<Print, PublicKey>,
    policy: Policy,
}
fn line(m: &Message) -> String {
    let (what, of) =
        m.answers.map_or(("says", "-".into()), |of| (if m.retracts { "retract" } else { "vote" }, of.to_string()));
    checked(&format!("{} {} {} {} {what} {of}", m.id, m.release, m.by, m.number))
}
/// A line of its own, with something at the end that shows if a letter of it ever changed.
fn checked(line: &str) -> String {
    format!("\n{line} {}\n", Print::of(line.as_bytes()))
}
/// A line that was only half written, or that changed, is no line.
fn whole(line: &str) -> Option<&str> {
    line.rsplit_once(' ').filter(|(line, sum)| Print::of(line.as_bytes()).to_string() == *sum).map(|(line, _)| line)
}
/// A file here that isn't a message, as it was when we looked. It's only read again once it changes.
fn damaged(path: &Path) -> R<String> {
    let (about, name) = (fs::metadata(path)?, path.file_stem().unwrap_or_default().to_string_lossy());
    let when = about.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    Ok(format!("damaged {name} {} {when}", about.len()))
}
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
            || self.aside.contains_key(&id)
            || self.passed.get(&id).is_some_and(|by| self.policy.banned(*by))
    }
    /// What this writer said, if they were banned.
    pub(crate) fn aside_by(&self, by: PublicKey) -> Option<Vec<(Print, PathBuf)>> {
        let all = self.aside.iter().filter(|(_, (who, ..))| *who == by);
        self.policy.banned(by).then(|| all.map(|(id, (.., path))| (*id, path.clone())).collect())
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
        let off = self.policy.settings().is_some_and(|rules| rules.off == Some(1));
        let no = if self.policy.banned(by) {
            "removed"
        } else if off {
            "off"
        } else {
            "paused"
        };
        self.policy.check_post(by).map_err(|_| Refused(no).into())
    }
    /// How much here counts towards the most a community holds. It's everybody's, the host's too.
    fn every(&self) -> usize {
        self.all().filter(|(m, _)| !self.policy.banned(m.by)).count()
    }
    /// Whether it's full. The last places are only for taking something back.
    fn full(&self, back: bool) -> bool {
        let spare = if back { 0 } else { ADMISSION };
        self.every() >= CANDIDATES - spare || self.all.len() + self.aside.len() >= TOTAL - spare
    }
    /// Whether there's room for anything more that somebody says.
    pub(crate) fn room(&self) -> R<()> {
        if self.full(false) { Err(Refused("full").into()) } else { Ok(()) }
    }
    /// How many files a chapter has, wherever they are.
    fn files(&self, release: Print) -> usize {
        let aside = self.aside.values().filter(|(_, about, _)| *about == release);
        self.all().filter(|(m, _)| m.release == release).count() + aside.count()
    }
    /// Whether there's room for this, and it answers something that's here. What was put aside only takes up
    /// room as files, in its chapter and in all.
    pub(crate) fn admits(&self, m: &Message, group: PublicKey) -> R<()> {
        if let Some(of) = m.answers {
            if self.aside.contains_key(&of) {
                return Err(Refused("aside").into());
            }
            let found = self.all.get(&of).filter(|(of, _)| of.answers.is_none() && of.release == m.release);
            if found.is_none_or(|(of, _)| (of.by == m.by) != m.retracts) {
                return Err(Refused("gone").into());
            }
            if self.all().any(|(other, _)| (other.answers, other.by, other.retracts) == (m.answers, m.by, m.retracts)) {
                return Err(Refused("twice").into());
            }
        }
        let (mut chapter, mut theirs, mut share) = (0, 0, 0);
        for (other, _) in self.all() {
            if self.policy.banned(other.by) {
                continue;
            }
            let here = other.release == m.release;
            if !other.retracts {
                chapter += usize::from(here);
                theirs += usize::from(other.by == m.by);
                share += usize::from(here && other.by == m.by);
            }
        }
        if self.full(m.retracts) {
            return Err(Refused("full").into());
        }
        // What was put aside is still a file, and it may come back. The last places are for taking something back.
        if self.files(m.release) >= CANDIDATES - if m.retracts { 0 } else { ADMISSION } {
            return Err(Refused("chapter").into());
        }
        if m.retracts || m.by == group {
            return Ok(());
        }
        if chapter >= ADMISSION {
            return Err(Refused("chapter").into());
        }
        match (share >= SHARE, theirs >= EACH) {
            (_, true) => Err(Refused("most").into()),
            (true, _) => Err(Refused("share").into()),
            _ => Ok(()),
        }
    }
    pub(crate) fn add(&mut self, m: Message, at: PathBuf) {
        self.all.insert(m.id, (m, at));
    }
}
impl Folder {
    pub(crate) fn kept(&self) -> R<Kept> {
        let policy = History::read(self)?.policy;
        self.kept_by(policy)
    }
    /// The same, for somebody who has the decisions open already.
    pub(super) fn kept_by(&self, policy: Policy) -> R<Kept> {
        // First, so something that's moved meanwhile is seen twice and never missed.
        let back = self.bring_back(&policy)?;
        // One letter that can't be read only costs its own line.
        let known = fs::read(self.dir.join(LIST)).unwrap_or_default();
        let known = String::from_utf8_lossy(&known);
        let passed = known.lines().filter_map(whole).filter_map(|line| {
            let (id, by) = line.strip_prefix(PASSED)?.split_once(' ')?;
            Some((Print::read(id)?, PublicKey::read(by)?))
        });
        let passed = passed.collect();
        let bad: BTreeSet<_> = known.lines().filter_map(whole).filter(|line| line.starts_with("damaged ")).collect();
        let mut known: BTreeMap<_, _> = known.lines().filter_map(whole).filter_map(read).collect();
        let (mut all, mut new) = (BTreeMap::new(), String::new());
        let here = self.here(|_| true)?.into_iter().flat_map(|(r, paths)| paths.into_iter().map(move |p| (r, p)));
        for (release, path) in here.chain(back) {
            let name = path.file_stem().and_then(|name| name.to_str()).and_then(|name| name.split_once('-'));
            let Some(id) = name.and_then(|(_, id)| Print::read(id)).filter(|id| !all.contains_key(id)) else {
                continue;
            };
            let right = |m: &Message| m.id == id && m.release == release;
            let message = known.remove(&id).filter(right).or_else(|| {
                let was = damaged(&path).ok()?;
                if bad.contains(&*was) {
                    return None;
                }
                // One that can't be opened just now may be fine.
                let raw = data(&path).ok()?;
                let m = Message::read(&raw, self.group).filter(right);
                new.push_str(&m.as_ref().map_or_else(|| checked(&was), line));
                m
            });
            match message {
                Some(m) if policy.banned(m.by) => self.put_aside(m.by, &path)?,
                Some(m) => _ = all.insert(id, (m, path)),
                None => {}
            }
        }
        if !new.is_empty() {
            self.remember(&new)?;
        }
        let mut aside = BTreeMap::new();
        for (release, path) in self.put_by()? {
            let by = path.parent().and_then(|dir| PublicKey::read(dir.file_name()?.to_str()?));
            let id = path.file_stem().and_then(|name| Print::read(name.to_str()?.split_once('-')?.1));
            aside.extend(id.zip(by).filter(|(_, by)| policy.banned(*by)).map(|(id, by)| (id, (by, release, path))));
        }
        Ok(Kept { all, aside, passed, policy })
    }
    fn remember(&self, lines: &str) -> R<()> {
        let mut list = fs::OpenOptions::new().append(true).create(true).open(self.dir.join(LIST))?;
        Ok(list.write_all(lines.as_bytes())?)
    }
    /// Keeps what a host sent, and says whether it did. They may not be honest, so nothing from a banned writer goes in. It's
    /// remembered, up to a point, so it isn't fetched each time.
    pub(crate) fn hear(&self, kept: &mut Kept, id: Print, sent: &[u8]) -> R<bool> {
        if kept.has(id) {
            return Ok(false);
        }
        let Some((hint, raw)) = managed::open(sent) else { return Ok(false) };
        let Some(m) = Message::read(raw, self.group).filter(|m| m.id == id) else { return Ok(false) };
        if kept.policy.banned(m.by) {
            if kept.passed.len() < TOTAL {
                self.remember(&checked(&format!("{PASSED}{id} {}", m.by)))?;
                kept.passed.insert(id, m.by);
            }
            return Ok(false);
        }
        // You may say something in this chapter while this goes on, and take it all back, so that always fits.
        if kept.files(m.release) >= CANDIDATES - 2 * SHARE || kept.admits(&m, self.group).is_err() {
            return Ok(false);
        }
        self.note(m.release, id, &hint)?;
        kept.add(m, self.store(&m, raw)?);
        Ok(true)
    }
    /// Writes down a message that's been checked and has room.
    pub(crate) fn store(&self, m: &Message, raw: &[u8]) -> R<PathBuf> {
        let at = self.dir.join(format!("{}-{}.comment", m.release, m.id));
        disk::secret(&at, raw)?;
        self.remember(&line(m))?;
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discussion::{Response, json};

    #[test]
    fn what_is_put_aside_still_counts_towards_the_most_there_can_be() {
        let eve = ferry_core::SecretKey::from_bytes([[7; 32]; 2]).public();
        let m = |n: usize| {
            let id = Print::of(&n.to_le_bytes());
            Message { id, by: eve, number: 1, retracts: false, answers: None, release: id }
        };
        let aside = |n| (0..n).map(|n| (m(n).id, (eve, m(n).release, PathBuf::new()))).collect();
        let none = Policy::new(eve);
        let mut kept =
            Kept { all: BTreeMap::new(), aside: aside(TOTAL - ADMISSION), passed: BTreeMap::new(), policy: none };
        assert!(kept.room().is_err() && kept.admits(&m(TOTAL), eve).is_err());
        kept.aside.pop_last();
        assert!(kept.room().is_ok() && kept.admits(&m(TOTAL), eve).is_ok());
    }
    #[test]
    fn what_is_put_aside_in_a_chapter_counts_towards_its_files() {
        let eve = ferry_core::SecretKey::from_bytes([[7; 32]; 2]).public();
        let release = Print::of(b"one");
        let m = |n: usize| {
            let id = Print::of(&n.to_le_bytes());
            Message { id, by: eve, number: 1, retracts: false, answers: None, release }
        };
        let some = CANDIDATES - ADMISSION;
        let aside = (0..some).map(|n| (m(n).id, (eve, release, PathBuf::new()))).collect();
        let all = BTreeMap::from([(m(TOTAL).id, (m(TOTAL), PathBuf::new()))]);
        let mut kept = Kept { all, aside, passed: BTreeMap::new(), policy: Policy::new(eve) };
        let no = kept.admits(&m(some), eve).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(no.contains("full") && !no.contains("4,096"), "it may show only a few comments: {no}");
        assert!(kept.admits(&Message { release: Print::of(b"two"), ..m(some) }, eve).is_ok());
        let back = Message { retracts: true, answers: Some(m(TOTAL).id), ..m(some) };
        assert!(kept.admits(&back, eve).is_ok(), "the last places are for taking something back");
        kept.aside.extend((some..CANDIDATES - 1).map(|n| (m(n).id, (eve, release, PathBuf::new()))));
        assert!(kept.admits(&back, eve).is_err(), "one more could never be listed");
    }
    #[test]
    fn a_host_leaves_room_for_what_you_say_while_a_swap_goes_on() -> R<()> {
        let tmp =
            crate::discussion::tests::Local(std::env::temp_dir().join(format!("ferry-room-{}", getrandom::u64()?)));
        let (dir, identity) = (tmp.0.join("talk"), tmp.0.join("writer"));
        disk::make(&dir)?;
        let ben = ferry_core::SecretKey::from_bytes([[7; 32]; 2]);
        let (group, release) = (ben.public(), Print::of(b"one"));
        let f = Folder { group, dir, identity, row: Some(json!({ "mine": false })) };
        let comment = Print::of(b"said");
        let said = Message { id: comment, by: group, number: 1, retracts: false, answers: None, release };
        let back = Response { by: group, number: 2, to: group, about: release, comment, action: "retract".into() };
        let sent = [b"{}\n", &ferry_core::list::seal(&back, &ben)?[..]].concat();
        let id = Print::of(&serde_json::to_vec(&back)?);
        let most = CANDIDATES - 2 * SHARE - 1;
        let aside = (0..most).map(|n| (Print::of(&n.to_le_bytes()), (group, release, PathBuf::new()))).collect();
        let all = BTreeMap::from([(comment, (said, PathBuf::new()))]);
        let mut kept = Kept { all, aside, passed: BTreeMap::new(), policy: Policy::new(group) };
        assert!(!f.hear(&mut kept, id, &sent)?);
        kept.aside.pop_last();
        assert!(f.hear(&mut kept, id, &sent)?);
        Ok(())
    }
}
