//! A folder's time is a hint to look inside. Only the files themselves say what changed.
use super::{Changes, plugged, walk};
use crate::{
    R, coming,
    shelf::{Shelf, Stamp},
};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs,
    path::PathBuf,
};

struct Folder {
    was: Stamp,
    dirs: Vec<PathBuf>,
    names: Vec<OsString>,
}
#[derive(Default)]
pub(crate) struct Folders {
    all: HashMap<PathBuf, Folder>,
    #[cfg(test)]
    pub(crate) listed: usize,
}
impl Folders {
    /// A full look includes edits in place and drives whose folder times can't be trusted. In between, list every
    /// changed folder and every one still settling. For a folder that went away, ask its nearest surviving parent.
    pub(crate) fn changes(&mut self, shelf: &Shelf, last: &Changes, full: bool) -> R<Changes> {
        plugged(shelf)?;
        let mut known = full.then(|| shelf.stamps()).transpose()?;
        let mut missing = HashSet::new();
        let mut check = HashSet::new();
        if !full {
            for at in last.keys() {
                missing.insert(at.clone());
                if let Some(parent) = at.ancestors().skip(1).find(|dir| self.all.contains_key(*dir)) {
                    check.insert(parent);
                }
            }
        }
        #[cfg(test)]
        {
            self.listed = 0;
        }
        let mut out = Changes::new();
        let mut skipped = HashSet::new();
        let mut todo = vec![shelf.root.clone()];
        let mut next = HashMap::with_capacity(self.all.len());
        while let Some(dir) = todo.pop() {
            let meta = fs::symlink_metadata(&dir)?;
            if !meta.is_dir() {
                return Err("The folder changed while Ferry was looking".into());
            }
            let was = Stamp::of(&meta);
            let mut old = self.all.remove(&dir);
            if !full
                && !check.contains(dir.as_path())
                && old.as_ref().is_some_and(|f| f.was == was)
                && let Some(old) = old.take()
            {
                todo.extend(old.dirs.iter().cloned());
                next.insert(dir, old);
                continue;
            }
            #[cfg(test)]
            {
                self.listed += 1;
            }
            let (mut dirs, mut found) = (Vec::new(), walk::Contents::default());
            match walk::list(&dir, &mut dirs, &mut found) {
                Ok(true) => {}
                Err(e) if dir == shelf.root => return Err(e.into()),
                // A partial listing can't confirm a deletion or a whole chapter. The next look lists this folder
                // again even if its time hasn't changed.
                _ => {
                    skipped.insert(dir);
                    continue;
                }
            }
            if !full && let Some(old) = old {
                missing.extend(old.names.into_iter().map(|name| dir.join(name)));
            }
            let mut names = Vec::with_capacity(found.0.len());
            for (path, now) in found.0 {
                if let Some(name) = path.file_name() {
                    names.push(name.to_owned());
                }
                let before = match &mut known {
                    Some(all) => all.remove(&path),
                    None => {
                        missing.remove(&path);
                        shelf.stamp(&path)?
                    }
                };
                if before != Some(now) {
                    out.insert(path, Some(now));
                }
            }
            todo.extend(dirs.iter().cloned());
            next.insert(dir, Folder { was, dirs, names });
        }
        if let Some(all) = known {
            out.extend(all.into_keys().filter(|at| !coming::is_list(at)).map(|at| (at, None)));
        } else {
            for (dir, old) in self.all.drain() {
                missing.extend(old.names.into_iter().map(|name| dir.join(name)));
            }
            for at in missing {
                if shelf.stamp(&at)?.is_some() {
                    out.insert(at, None);
                }
            }
        }
        if !skipped.is_empty() {
            out.retain(|at, _| !at.ancestors().any(|dir| skipped.contains(dir)));
        }
        if next.values().all(|d| d.names.is_empty()) && !out.is_empty() {
            return Err("The folder is empty now, so what you share stays as it was".into());
        }
        self.all = next;
        Ok(out)
    }
    #[cfg(test)]
    pub(crate) fn changed(&mut self, at: &std::path::Path) {
        if let Some(folder) = self.all.get_mut(at) {
            folder.was.size = -1;
        }
    }
}
