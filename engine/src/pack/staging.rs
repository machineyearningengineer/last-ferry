//! Only the writer that created a temporary file may discard it.
use crate::R;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub(super) struct Stage {
    path: PathBuf,
    pub(super) file: File,
    pending: bool,
}

impl Stage {
    pub(super) fn new(dir: &Path) -> R<Self> {
        // Outside the .ferry-*.part namespace swept by older copies of Ferry.
        let nonce = getrandom::u64().map_err(|_| "Couldn't make a temporary file name")?;
        let path = dir.join(format!(".pack-{nonce:016x}.part"));
        let file = OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
        Ok(Self { path, file, pending: true })
    }

    /// A concurrent writer can take the destination between the check and this rename.
    pub(super) fn publish(&mut self, to: &Path) -> io::Result<()> {
        renameat_with(CWD, &self.path, CWD, to, RenameFlags::NOREPLACE)?;
        self.pending = false;
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.pending {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::{R, entry::tests::Home};
    use serde_json::json;
    use std::fs;

    #[test]
    fn packing_preserves_a_preexisting_part() -> R<()> {
        let source = Home::new("packing-preserves");
        source.put("Story/1.cbz", 1);
        let to = source.0.join("shelf.ferry");
        let part = to.with_added_extension("part");
        fs::write(&part, b"unfinished download")?;
        source.ask("pack", json!({"to": to}))?;
        assert_eq!(fs::read(&part)?, b"unfinished download");
        Ok(())
    }

    #[test]
    fn unpacking_preserves_a_preexisting_part() -> R<()> {
        let source = Home::new("unpacking-preserves");
        source.put("Story/1.cbz", 1);
        let to = source.0.join("shelf.ferry");
        source.ask("pack", json!({"to": to}))?;
        let target = Home::new("unpacking-target");
        let part = target.0.join("comics/.ferry-unpack.part");
        fs::write(&part, b"unfinished download")?;
        target.ask("unpack", json!({"from": to}))?;
        assert_eq!(fs::read(&part)?, b"unfinished download");
        assert_eq!(fs::read(target.0.join("comics/Story/1.cbz"))?, fs::read(source.0.join("comics/Story/1.cbz"))?);
        Ok(())
    }

    #[test]
    fn only_one_writer_can_publish_and_the_loser_cleans_up_its_own_file() -> R<()> {
        use std::io::Write;
        let target = Home::new("packing-publish");
        let to = target.0.join("shelf.ferry");
        let mut one = super::Stage::new(&target.0)?;
        let mut two = super::Stage::new(&target.0)?;
        let lost = two.path.clone();
        one.file.write_all(b"first")?;
        two.file.write_all(b"second")?;
        one.publish(&to)?;
        assert_eq!(two.publish(&to).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        drop(two);
        assert!(!lost.exists());
        assert_eq!(fs::read(to)?, b"first");
        Ok(())
    }

    #[test]
    fn independent_homes_can_unpack_into_the_same_folder_together() -> R<()> {
        use crate::{action::Asked, pack::UNPACK};
        let sources = [Home::new("packing-a"), Home::new("packing-b")];
        let target = Home::new("packing-race");
        let folder = target.0.join("comics");
        for (n, source) in [1, 2].into_iter().zip(&sources) {
            source.put("Story/1.cbz", n);
            source.ask("pack", json!({"to": source.0.join("shelf.ferry")}))?;
        }
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for source in &sources {
                scope.spawn(|| {
                    let told = json!({"from": source.0.join("shelf.ferry")});
                    let asked = Asked {
                        folder: &folder,
                        home: &source.0.join("new"),
                        told: told.as_object().unwrap(),
                        say: &|_| {},
                    };
                    start.wait();
                    let answer = UNPACK.run(&asked).unwrap();
                    assert!(answer.well, "{:?}", answer.data);
                });
            }
        });
        let mut original = sources.map(|s| fs::read(s.0.join("comics/Story/1.cbz")).unwrap());
        let mut restored = [fs::read(folder.join("Story/1.cbz"))?, fs::read(folder.join("Story/1 (2).cbz"))?];
        original.sort();
        restored.sort();
        assert_eq!(original, restored);
        Ok(())
    }

    #[test]
    fn space_is_reserved_for_a_different_comic_even_when_the_name_and_size_match() -> R<()> {
        use crate::pack::{Packed, unpack::needed};
        let target = Home::new("unpack-space");
        let folder = target.0.join("comics").canonicalize()?;
        let files = [Packed {
            path: "One.cbz".into(),
            bytes: 3,
            print: ferry_core::Print::of(b"new"),
            small: false,
            start: 0,
            size: 3,
        }];
        assert_eq!(needed(&folder, &files), 3);
        fs::write(folder.join("One.cbz"), b"old")?;
        assert_eq!(needed(&folder, &files), 3);
        fs::write(folder.join("One (2).cbz"), b"new")?;
        assert_eq!(needed(&folder, &files), 0);
        fs::write(folder.join("One.cbz"), b"new")?;
        assert_eq!(needed(&folder, &files), 0);
        Ok(())
    }
}
