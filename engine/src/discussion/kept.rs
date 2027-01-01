//! What's here in a community, without the words: who said it, where, and what it answers. Checking every signature again
//! for each message that arrives would take seconds, so what was checked is written down beside them.
use super::{
    ADMISSION, BTreeMap, BTreeSet, CANDIDATES, Folder, History, Path, PathBuf, Print, PublicKey, R, data, disk, fs,
    managed::Message,
};
use ferry_discussion::Policy;
use std::{
    collections::btree_map::Values,
    io::{ErrorKind, Write},
    time::UNIX_EPOCH,
};

/// What one member can say and vote for in one chapter, so it takes many people to fill it.
pub(super) const SHARE: usize = 256;
/// What one member can say and vote for in all.
const EACH: usize = 4096;
/// How much of a community can come from other people. What's left is for taking things back.
const ROOM: usize = CANDIDATES - ADMISSION;
const LIST: &str = "kept.txt";
const ASIDE: &str = "aside";

/// Why a message wasn't kept, in one word that one Ferry can tell another. Each shows words of its own for it.
#[derive(Debug)]
pub(crate) struct Refused(pub(crate) &'static str);
/// Each reason, whether it may pass, and the words for whoever wrote it.
const WHY: [(&str, bool, &str); 11] = [
    ("off", true, "Comments are off in this community just now"),
    ("paused", true, "New people can't comment in this community just now"),
    ("full", true, "This community is full, so nothing more can be added"),
    ("chapter", true, "This chapter is full. It has 4,096 comments and votes"),
    ("share", true, "You've said as much as one member can in this chapter"),
    ("most", true, "You've said as much as one member can in this community"),
    ("removed", true, "You can't write in this community any more"),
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
    /// Whether there's room for anything more that somebody says.
    pub(crate) fn room(&self) -> R<()> {
        if self.every() >= ROOM { Err(Refused("full").into()) } else { Ok(()) }
    }
    /// Whether there's room for this, and it answers something that's here. Somebody who was banned takes up none.
    pub(crate) fn admits(&self, m: &Message, group: PublicKey) -> R<()> {
        if let Some(of) = m.answers {
            let found = self.all.get(&of).filter(|(of, _)| of.answers.is_none() && of.release == m.release);
            if found.is_none_or(|(of, _)| (of.by == m.by) != m.retracts) {
                return Err(Refused("gone").into());
            }
            if self.all().any(|(other, _)| (other.answers, other.by, other.retracts) == (m.answers, m.by, m.retracts)) {
                return Err(Refused("twice").into());
            }
        }
        let (mut chapter, mut theirs, mut share, mut files) = (0, 0, 0, 0);
        for (other, _) in self.all() {
            if self.policy.banned(other.by) {
                continue;
            }
            let here = other.release == m.release;
            files += usize::from(here);
            if !other.retracts {
                chapter += usize::from(here);
                theirs += usize::from(other.by == m.by);
                share += usize::from(here && other.by == m.by);
            }
        }
        if self.every() >= if m.retracts { CANDIDATES } else { ROOM } || files >= CANDIDATES {
            return Err(Refused("full").into());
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
/// Everything in a folder. One that isn't there has nothing in it.
fn inside(dir: &Path) -> R<Vec<PathBuf>> {
    match fs::read_dir(dir) {
        Ok(all) => Ok(all.map(|one| one.map(|one| one.path())).collect::<Result<_, _>>()?),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}
/// Moves a message. Another program may be doing the same, and then it's done.
fn travel(path: &Path, to: &Path) -> R<()> {
    match path.file_name().map(|name| fs::rename(path, to.join(name))) {
        Some(Err(e)) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}
impl Folder {
    pub(crate) fn kept(&self) -> R<Kept> {
        let policy = History::read(self)?.policy;
        self.kept_by(policy)
    }
    /// The same, for somebody who has the decisions open already.
    pub(super) fn kept_by(&self, policy: Policy) -> R<Kept> {
        self.bring_back(&policy)?;
        // One letter that can't be read only costs its own line.
        let known = fs::read(self.dir.join(LIST)).unwrap_or_default();
        let known = String::from_utf8_lossy(&known);
        let bad: BTreeSet<_> = known.lines().filter_map(whole).filter(|line| line.starts_with("damaged ")).collect();
        let mut known: BTreeMap<_, _> = known.lines().filter_map(whole).filter_map(read).collect();
        let (mut all, mut new) = (BTreeMap::new(), String::new());
        for (release, path) in
            self.here(|_| true)?.into_iter().flat_map(|(r, paths)| paths.into_iter().map(move |p| (r, p)))
        {
            let name = path.file_stem().and_then(|name| name.to_str()).and_then(|name| name.split_once('-'));
            let Some(id) = name.and_then(|(_, id)| Print::read(id)) else { continue };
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
        Ok(Kept { all, policy })
    }
    /// What somebody who was banned said goes here, so it never takes up room. It's all still there if they're let back in.
    fn aside(&self, by: PublicKey) -> PathBuf {
        self.dir.join(ASIDE).join(by.to_string())
    }
    /// Everybody with something put aside. In a folder of your own nothing ever is.
    fn writers(&self) -> R<Vec<PathBuf>> {
        if self.row.is_some() { inside(&self.dir.join(ASIDE)) } else { Ok(vec![]) }
    }
    fn put_aside(&self, by: PublicKey, path: &Path) -> R<()> {
        let to = self.aside(by);
        disk::make(&to)?;
        travel(path, &to)
    }
    /// What's put aside, and which release it's about.
    pub(super) fn put_by(&self) -> R<Vec<(Print, PathBuf)>> {
        let mut all = vec![];
        for path in self.writers()?.iter().map(|by| inside(by)).collect::<R<Vec<_>>>()?.into_iter().flatten() {
            let name = path.file_name().and_then(|name| name.to_str()).filter(|name| name.ends_with(".comment"));
            all.extend(name.and_then(|name| Print::read(name.split_once('-')?.0)).map(|release| (release, path)));
        }
        Ok(all)
    }
    /// What's here to read, with what somebody who was banned said at the end. It's never shown, and a reply may need it.
    pub(super) fn selected(&self, keep: impl Fn(Print) -> bool) -> R<BTreeMap<Print, Vec<PathBuf>>> {
        let mut files = self.here(&keep)?;
        for (release, path) in self.put_by()?.into_iter().filter(|(release, _)| keep(*release)) {
            let batch = files.entry(release).or_default();
            if batch.len() < 2 * CANDIDATES {
                batch.push(path);
            }
        }
        Ok(files)
    }
    /// Puts back what somebody said once they aren't banned any more.
    pub(super) fn bring_back(&self, policy: &Policy) -> R<()> {
        for from in self.writers()? {
            let by = from.file_name().and_then(|name| name.to_str()).and_then(PublicKey::read);
            if by.is_none_or(|by| policy.banned(by)) {
                continue;
            }
            for path in inside(&from)?.iter().filter(|path| path.extension().is_some_and(|end| end == "comment")) {
                travel(path, &self.dir)?;
            }
            // Something that came meanwhile is there next time.
            _ = fs::remove_dir(&from);
        }
        Ok(())
    }
    fn remember(&self, lines: &str) -> R<()> {
        let mut list = fs::OpenOptions::new().append(true).create(true).open(self.dir.join(LIST))?;
        Ok(list.write_all(lines.as_bytes())?)
    }
    /// Writes down a message that's been checked and has room.
    pub(crate) fn store(&self, m: &Message, raw: &[u8]) -> R<PathBuf> {
        let at = self.dir.join(format!("{}-{}.comment", m.release, m.id));
        disk::secret(&at, raw)?;
        self.remember(&line(m))?;
        Ok(at)
    }
}
