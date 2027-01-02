//! What banned writers said. It's moved out of the way, and back again once they're let in.
use super::{BTreeMap, CANDIDATES, Folder, Path, PathBuf, Print, PublicKey, R, data, disk, fs};
use ferry_discussion::Policy;
use std::io::ErrorKind;

const ASIDE: &str = "aside";
/// How many are put back in one go.
const AT_ONCE: usize = if cfg!(test) { 4 } else { 1024 };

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
    /// What somebody who was banned said goes here, so it never takes up room. It's all still there if they're let back in.
    pub(super) fn aside(&self, by: PublicKey) -> PathBuf {
        self.dir.join(ASIDE).join(by.to_string())
    }
    /// Everybody with something put aside. In a folder of your own nothing ever is.
    fn writers(&self) -> R<Vec<PathBuf>> {
        if self.row.is_some() { inside(&self.dir.join(ASIDE)) } else { Ok(vec![]) }
    }
    pub(super) fn put_aside(&self, by: PublicKey, path: &Path) -> R<()> {
        let to = self.aside(by);
        disk::make(&to)?;
        travel(path, &to)
    }
    /// What's put aside, and which release it's about.
    pub(super) fn put_by(&self) -> R<Vec<(Print, PathBuf)>> {
        Ok(self.writers()?.iter().map(|by| said(by)).collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
    }
    /// What's here to read, with what was put aside. That's never shown while its writer is banned, and a reply may need it.
    pub(super) fn selected(&self, keep: impl Fn(Print) -> bool) -> R<BTreeMap<Print, Vec<PathBuf>>> {
        let aside = self.put_by()?;
        let mut files = self.here(&keep)?;
        for (release, path) in aside.into_iter().filter(|(release, _)| keep(*release)) {
            let batch = files.entry(release).or_default();
            if batch.len() < 2 * CANDIDATES {
                batch.push(path);
            }
        }
        Ok(files)
    }
    /// Puts back what somebody said once they aren't banned any more, a little each time because it can be a lot. Gives back
    /// what's still to move. It counts as much as the rest, so nobody ever sees half of it.
    pub(super) fn bring_back(&self, policy: &Policy) -> R<Vec<(Print, PathBuf)>> {
        let (mut left, mut still) = (AT_ONCE, vec![]);
        for from in self.writers()? {
            let by = from.file_name().and_then(|name| name.to_str()).and_then(PublicKey::read);
            if by.is_none_or(|by| policy.banned(by)) {
                continue;
            }
            for (release, path) in said(&from)? {
                if left == 0 {
                    still.push((release, path));
                } else {
                    left -= 1;
                    travel(&path, &self.dir)?;
                }
            }
            // Something that came meanwhile is there next time.
            _ = fs::remove_dir(&from);
        }
        Ok(still)
    }
    /// What you said yourself and that's put aside.
    pub(super) fn own_aside(&self) -> R<Vec<(Print, PathBuf)>> {
        said(&self.aside(self.key()?.public()))
    }
}
/// The messages of one writer that were put aside, and which release each is about.
fn said(by: &Path) -> R<Vec<(Print, PathBuf)>> {
    let about = |path: &PathBuf| Print::read(path.file_name()?.to_str()?.strip_suffix(".comment")?.split_once('-')?.0);
    Ok(inside(by)?.into_iter().filter_map(|path| Some((about(&path)?, path))).collect())
}
/// Where a message is when it isn't put aside. The words about it are always beside that.
pub(super) fn usual(path: &Path) -> PathBuf {
    let talk = path.ancestors().nth(2).filter(|aside| aside.ends_with(ASIDE)).and_then(Path::parent);
    talk.zip(path.file_name()).map_or_else(|| path.into(), |(talk, name)| talk.join(name))
}
/// A message that may have been put back since we looked.
pub(super) fn raw(path: &Path) -> R<Vec<u8>> {
    data(path).or_else(|_| data(&usual(path)))
}
