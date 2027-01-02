//! A folder can deliver a notice before its pieces. Keep verification metadata on
//! this device only. A different folder or a rebuilt index can start cold.
use super::*;
use crate::shelf::Stamp;
use std::{collections::BTreeMap, os::unix::fs::MetadataExt, path::PathBuf};

type Seen = BTreeMap<String, (u64, Stamp)>;
pub(crate) struct Folder {
    pub(super) root: PathBuf,
    seen: Seen,
    notice: Option<Stamp>,
    #[cfg(test)]
    pub(super) traffic: (usize, usize),
}

impl Folder {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            seen: Seen::new(),
            notice: None,
            #[cfg(test)]
            traffic: (0, 0),
        }
    }
    pub(super) fn at(&self, thing: Thing) -> PathBuf {
        self.root.join(thing.path().trim_start_matches('/'))
    }
    pub(super) fn load(&mut self, shelf: &Shelf) -> R<()> {
        self.seen = shelf.own("note stamps")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Ok(())
    }
    pub(super) fn save(&mut self, shelf: &Shelf, all: &Closed) -> R<()> {
        let keep: HashSet<_> = all.notes.iter().map(|(p, _)| p.to_string()).collect();
        self.seen.retain(|p, _| keep.contains(p));
        shelf.set("note stamps", &serde_json::to_string(&self.seen)?)
    }
    fn read(&mut self, at: &Path) -> R<Vec<u8>> {
        let bytes = fs::read(at)?;
        #[cfg(test)]
        {
            self.traffic.0 += bytes.len();
        }
        Ok(bytes)
    }
    fn write(&mut self, at: &Path, bytes: &[u8]) -> R<()> {
        fs::create_dir_all(at.parent().unwrap_or(&self.root))?;
        disk::secret(at, bytes)?;
        #[cfg(test)]
        {
            self.traffic.1 += bytes.len();
        }
        Ok(())
    }
    fn ensure(&mut self, print: Print, bytes: &[u8]) -> R<()> {
        let at = self.at(Thing::File(print));
        let key = print.to_string();
        if let Ok(m) = fs::metadata(&at) {
            let stamp = (m.dev(), Stamp::of(&m));
            if m.len() == bytes.len() as u64 && (self.seen.get(&key) == Some(&stamp) || self.read(&at)? == bytes) {
                self.seen.insert(key, stamp);
                return Ok(());
            }
        }
        self.write(&at, bytes)?;
        let m = fs::metadata(&at)?;
        self.seen.insert(key, (m.dev(), Stamp::of(&m)));
        Ok(())
    }
}

/// What's in a folder under the name your devices share.
pub(crate) enum Left {
    /// A notice they signed. The notes it leads to may still be on their way.
    Notice,
    Nothing,
    /// Something, but not a whole notice.
    Damaged,
}
impl Ours {
    /// Whether the notice under this name has reached a folder. A folder that isn't there, and a notice from a newer Ferry,
    /// are errors: nobody may take either for a place with nothing in it.
    pub(crate) fn left_in(&self, root: &Path) -> R<Left> {
        let name = Thing::Newest(self.name());
        let mut folder = Folder::new(root.into());
        let notice = match fs::metadata(folder.at(name)) {
            Ok(m) if !m.is_file() || m.len() > Latest::MOST => return Ok(Left::Damaged),
            _ => folder.get(name, Latest::MOST).map_err(|e| format!("I can't read {}: {e}", root.display()))?,
        };
        match notice.map(|notice| list::open::<Latest>(&notice, self.name())) {
            None => Ok(Left::Nothing),
            Some(Ok(_)) => Ok(Left::Notice),
            Some(Err(Fault::Newer)) => Err(Fault::Newer.into()),
            Some(Err(_)) => Ok(Left::Damaged),
        }
    }
    /// Moves a notice out of the way, for somebody who knows the notes it leads to won't come. It's kept beside where it was.
    pub(crate) fn set_aside(&self, root: &Path) -> R<()> {
        let at = Folder::new(root.into()).at(Thing::Newest(self.name()));
        let (Some(by), Some(file)) = (at.parent(), at.file_name()) else { return Ok(()) };
        if fs::symlink_metadata(&at).is_ok() {
            fs::rename(&at, disk::free_name(by, &format!("{}-old", file.to_string_lossy())))?;
        }
        Ok(())
    }
    /// Takes its notes out of a folder. Everybody who still goes by this name puts them back. Whoever else can write there
    /// can put anything under this name, so only a folder that can't be reached is trouble: the rest is as good as gone.
    pub(crate) fn clear(&self, root: &Path) -> R<()> {
        if !root.is_dir() {
            return Err(format!("I can't reach {}", root.display()).into());
        }
        let mut folder = Folder::new(root.into());
        let name = Thing::Newest(self.name());
        if let Ok(Some(notice)) = folder.get(name, Latest::MOST)
            && let Ok(top) = list::open::<Latest>(&notice, self.name()).map(|notice| notice.list)
        {
            let nothing = Closed { notice: vec![], print: top, notes: vec![] };
            // A piece that can't be read can't be found either, and nobody else can open it.
            for print in self.fetch(top, &nothing, &mut folder).map_or(vec![top], |heard| heard.notes) {
                let _ = gone(&folder.at(Thing::File(print)));
            }
        }
        let _ = gone(&folder.at(name));
        Ok(())
    }
}
fn gone(at: &Path) -> R<()> {
    match fs::remove_file(at) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

impl Spot for Folder {
    fn folder(&mut self) -> Option<&mut Folder> {
        Some(self)
    }
    fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
        let at = self.at(thing);
        if matches!(thing, Thing::Newest(_)) {
            self.notice = None;
        }
        match fs::metadata(&at) {
            // Reading a pipe somebody put there would never end.
            Ok(m) if !m.is_file() => Err(format!("{} isn't a file", at.display()).into()),
            Ok(m) if m.len() > most => Err(Fault::TooBig.into()),
            Ok(m) => {
                if matches!(thing, Thing::Newest(_)) {
                    self.notice = Some(Stamp::of(&m));
                }
                let bytes = self.read(&at)?;
                if let Thing::File(p) = thing
                    && Print::of(&bytes) == p
                {
                    self.seen.insert(p.to_string(), (m.dev(), Stamp::of(&m)));
                }
                Ok(Some(bytes))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.root.is_dir() => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn put(&mut self, name: Thing, all: &Closed, _: &[u8], old: &[Print]) -> R<()> {
        for (print, bytes) in &all.notes {
            self.ensure(*print, bytes)?;
        }
        // A cloud drive may have delivered a newer notice while we were writing pieces.
        let at = self.at(name);
        let now = match fs::metadata(&at) {
            Ok(m) => Some(Stamp::of(&m)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if now != self.notice {
            return Err("The shared folder changed during sync. Try again.".into());
        }
        self.write(&at, &all.notice)?;
        // Only remove notes this one takes over from. Another device may be writing its own.
        for print in old.iter().filter(|print| all.note(print).is_none()) {
            gone(&self.at(Thing::File(*print)))?;
        }
        Ok(())
    }
}
