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
    path::{Path, PathBuf},
};

struct Folder {
    was: Stamp,
    dirs: Vec<PathBuf>,
    names: Vec<OsString>,
}
#[derive(Default)]
pub(crate) struct Folders {
    all: HashMap<PathBuf, Folder>,
    // Where to compare against the index again. No observations survive a gap here.
    skipped: HashSet<PathBuf>,
    #[cfg(test)]
    pub(crate) listed: usize,
    #[cfg(test)]
    pub(crate) blocked: Option<PathBuf>,
}
fn under(at: &Path, roots: &HashSet<PathBuf>) -> bool {
    !roots.is_empty() && at.ancestors().any(|dir| roots.contains(dir))
}

impl Folders {
    /// A full look includes edits in place and drives whose folder times can't be trusted. In between, list every
    /// changed folder and every one still settling. For a folder that went away, ask its nearest surviving parent.
    pub(crate) fn changes(&mut self, shelf: &Shelf, last: &Changes, full: bool) -> R<Changes> {
        plugged(shelf)?;
        // Without a successful first walk, even a folder retry needs the index.
        let full = full || self.all.is_empty();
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
        // Keep the last successful walk intact until this one finishes.
        let mut kept = HashSet::with_capacity(self.all.len());
        let mut next = HashMap::new();
        while let Some(dir) = todo.pop() {
            let meta = fs::symlink_metadata(&dir)?;
            if !meta.is_dir() {
                return Err("The folder changed while Ferry was looking".into());
            }
            let was = Stamp::of(&meta);
            let old = self.all.get(&dir);
            if !full
                && !check.contains(dir.as_path())
                && let Some(old) = old
                && old.was == was
            {
                todo.extend(old.dirs.iter().cloned());
                kept.insert(dir);
                continue;
            }
            #[cfg(test)]
            {
                self.listed += 1;
            }
            let (mut dirs, mut found) = (Vec::new(), walk::Contents::default());
            let listing = walk::list(&dir, &mut dirs, &mut found);
            #[cfg(test)]
            let listing = if self.blocked.as_ref() == Some(&dir) { Ok(false) } else { listing };
            match listing {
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
                missing.extend(old.names.iter().map(|name| dir.join(name)));
            }
            // Cached children were dropped under a skipped root. Compare its fresh listing in bulk.
            if known.is_none() && self.skipped.contains(&dir) {
                known = Some(shelf.stamps()?);
            }
            let mut names = Vec::with_capacity(found.0.len());
            for (path, now) in found.0 {
                if let Some(name) = path.file_name() {
                    names.push(name.to_owned());
                }
                if !full {
                    missing.remove(&path);
                }
                let before = match &mut known {
                    Some(all) => all.remove(&path),
                    None => shelf.stamp(&path)?,
                };
                if before != Some(now) {
                    out.insert(path, Some(now));
                }
            }
            todo.extend(dirs.iter().cloned());
            next.insert(dir, Folder { was, dirs, names });
        }
        if !full {
            for (dir, old) in &self.all {
                if !kept.contains(dir) && !next.contains_key(dir) && !under(dir, &skipped) {
                    missing.extend(old.names.iter().map(|name| dir.join(name)));
                }
            }
            for at in missing {
                if under(&at, &skipped) {
                    continue;
                }
                if shelf.stamp(&at)?.is_some() {
                    out.insert(at, None);
                }
            }
            // A skipped root may itself have disappeared. Don't query for roots still blocked.
            if known.is_none() && self.skipped.iter().any(|dir| !under(dir, &skipped)) {
                known = Some(shelf.stamps()?);
            }
        }
        if let Some(all) = known {
            for at in all.into_keys() {
                if (full || at.parent().is_some_and(|dir| under(dir, &self.skipped))) && !coming::is_list(&at) {
                    out.insert(at, None);
                }
            }
        }
        if !skipped.is_empty() {
            out.retain(|at, _| !under(at, &skipped));
        }
        if !out.is_empty()
            && next.values().all(|d| d.names.is_empty())
            && kept.iter().all(|dir| self.all[dir].names.is_empty())
        {
            return Err("The folder is empty now, so what you share stays as it was".into());
        }
        self.skipped = skipped;
        self.all.retain(|dir, _| kept.contains(dir));
        self.all.extend(next);
        Ok(out)
    }
    #[cfg(test)]
    pub(crate) fn changed(&mut self, at: &std::path::Path) {
        if let Some(folder) = self.all.get_mut(at) {
            folder.was.size = -1;
        }
    }
}
