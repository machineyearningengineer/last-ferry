//! One page on its way, kept on the disk from its first byte.
use crate::{
    R,
    coming::{Note, place, waits},
    line::{Fill, Stop},
    page::Piece,
};
use ferry_core::Print;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

/// One page arriving. Every byte is on the disk as soon as it's here, so it carries on from there after anything.
pub(crate) struct Part {
    file: File,
    size: u64,
    at: PathBuf,
    done: PathBuf,
    /// If either of these is there, somebody paused it.
    held: [PathBuf; 2],
}
impl Part {
    pub(crate) fn at(root: &Path, print: &Print) -> PathBuf {
        place(root).join("pages").join(format!("{print}.part"))
    }
    pub(crate) fn open(root: &Path, note: &Note, print: &Print) -> R<Part> {
        let at = Part::at(root, print);
        fs::create_dir_all(place(root).join("pages"))?;
        let file = OpenOptions::new().create(true).append(true).open(&at)?;
        Ok(Part { size: file.metadata()?.len(), file, at, done: waits(root, print), held: note.holds(root) })
    }
    /// It's all here and it's right. If you have `whole`, it's written in one go.
    pub(crate) fn finish(mut self, whole: Option<&[u8]>) -> R<()> {
        if let Some(whole) = whole {
            self.empty()?;
            self.file.write_all(whole)?;
        }
        Ok(fs::rename(&self.at, &self.done)?)
    }
}
impl Fill for Part {
    fn size(&self) -> u64 {
        self.size
    }
    fn empty(&mut self) -> R<()> {
        self.file.set_len(0)?;
        self.size = 0;
        Ok(())
    }
    fn add(&mut self, some: &[u8]) -> R<()> {
        self.file.write_all(some)?;
        self.size += some.len() as u64;
        if self.held.iter().any(|at| at.exists()) { Err(Stop::Held.into()) } else { Ok(()) }
    }
}
impl Piece for Part {
    fn bytes(&self) -> R<Vec<u8>> {
        Ok(fs::read(&self.at)?)
    }
}
