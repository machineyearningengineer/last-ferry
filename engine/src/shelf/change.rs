//! A change to the index. Either all of it is kept, or none of it.
use super::Shelf;
use crate::R;

/// Whatever goes wrong before it's kept, dropping it takes it back. A shelf stuck halfway through a change would keep
/// everybody from saving their place.
#[must_use]
pub(crate) struct Change<'a>(&'a Shelf);
impl Drop for Change<'_> {
    fn drop(&mut self) {
        self.0.db.undo();
    }
}
impl Change<'_> {
    pub(crate) fn commit(self) -> R<()> {
        self.0.settle()?;
        self.finish()
    }
    /// The same, when nothing came or went, so every series is still in order.
    pub(crate) fn finish(self) -> R<()> {
        self.0.db.run("commit", []).map(drop)
    }
}
impl Shelf {
    pub(crate) fn complete(&self) -> R<()> {
        if self.own("scanning")?.is_some() {
            return Err("The last look didn't finish. Connect the drive and run `ferry look` again".into());
        }
        Ok(())
    }

    pub(crate) fn begin(&self) -> R<Change<'_>> {
        self.db.run("begin immediate", [])?;
        Ok(Change(self))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Temp;
    use super::*;
    use crate::{
        coming::{self, Note},
        scan::{self, Look},
        sign,
    };
    use ferry_core::{
        Print, SecretKey,
        archive::{SEAL, Writer},
        format::Release,
        list,
    };
    use std::{
        fs::{self, File},
        panic::{AssertUnwindSafe, catch_unwind},
        path::{Path, PathBuf},
    };

    fn cbz(at: &Path, n: u8, seal: Option<&[u8]>) {
        let page = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[n; 99]].concat();
        let (mut w, mut file) = (Writer::default(), vec![]);
        for (name, b) in [("1.png", Some(&page[..])), (SEAL, seal)] {
            if let Some(b) = b {
                file.extend(w.add(name, b).unwrap());
                file.extend(b);
            }
        }
        file.extend(w.finish().unwrap());
        fs::write(at, file).unwrap();
    }
    /// A folder with one comic in it, a shelf that somebody keeps open, and where its home is.
    fn one(t: &Temp) -> (PathBuf, Shelf) {
        let (home, root) = (t.0.join("home"), t.0.join("shelf"));
        fs::create_dir_all(&root).unwrap();
        cbz(&root.join("One.cbz"), 1, None);
        let shelf = Shelf::open(&home, &root).unwrap();
        look(&shelf).unwrap();
        sign::refresh(&shelf, &home).unwrap();
        (home, shelf)
    }
    fn look(shelf: &Shelf) -> R<()> {
        scan::scan(shelf, Look::New, Some(1)).map(drop)
    }
    /// Somebody else can still save their place, and the shelf that failed carries on.
    fn works(home: &Path, shelf: &Shelf) {
        let other = shelf.again(home).unwrap();
        let work = other.works(&[], 9).unwrap().into_iter().find(|w| w.same().is_some()).unwrap();
        other.read_to(&work, 1, false).unwrap();
        look(shelf).unwrap();
        sign::refresh(shelf, home).unwrap();
    }
    /// Lists a chapter with the same page as `cbz(n)`, signed by somebody else. Its page can't be deleted, because there's a
    /// folder in its place.
    fn listed(shelf: &Shelf, n: u8) -> (Note, Vec<u8>, PathBuf) {
        let (key, root) = (SecretKey::from_bytes([[7; 32]; 2]), &shelf.root);
        let at = root.with_extension("cbz");
        cbz(&at, n, None);
        let f = File::open(&at).unwrap();
        let files = scan::open(&at, &f, f.metadata().unwrap().len()).unwrap().pages.iter().map(|p| p.page()).collect();
        let (by, title) = (key.public(), "Two".to_string());
        let list = Release {
            by,
            title: title.clone(),
            number: 1,
            replaces: None,
            note: None,
            was: None,
            docks: vec![],
            files,
            about: None,
        };
        let raw = list::seal(&list, &key).unwrap();
        let (release, from) = (Print::of(&raw), format!("http://a.example/#{by}"));
        let note = Note { release, by, from, title, series: None, turn: 0, asleep: true };
        note.save(shelf, &raw).unwrap();
        let stuck = coming::waits(root, &list.files[0].print);
        fs::create_dir_all(&stuck).unwrap();
        (note, raw, stuck)
    }

    #[test]
    fn a_file_that_cant_be_deleted_while_signing_doesnt_lock_the_shelf() {
        let t = Temp::new();
        let (home, shelf) = one(&t);
        let (note, _, stuck) = listed(&shelf, 2);
        look(&shelf).unwrap();
        cbz(&shelf.root.join("Mine.cbz"), 2, None);
        look(&shelf).unwrap();
        let first = sign::refresh(&shelf, &home).unwrap_err().to_string();
        let again = sign::refresh(&shelf, &home).unwrap_err().to_string();
        assert_eq!(first, again, "the second try didn't get as far as the first");
        fs::remove_dir(&stuck).unwrap();
        works(&home, &shelf);
        assert!(coming::Note::open(&shelf.root, note.release).is_none() && shelf.stamps().unwrap().len() == 2);
    }
    #[test]
    fn a_file_that_cant_be_deleted_while_looking_doesnt_lock_the_shelf() {
        let t = Temp::new();
        let (home, shelf) = one(&t);
        let (note, raw, stuck) = listed(&shelf, 2);
        fs::rename(shelf.root.join(".ferry-coming"), t.0.join("later")).unwrap();
        cbz(&shelf.root.join("Mine.cbz"), 2, Some(&raw));
        look(&shelf).unwrap();
        fs::rename(t.0.join("later"), shelf.root.join(".ferry-coming")).unwrap();
        assert!(look(&shelf).is_err());
        fs::remove_dir(&stuck).unwrap();
        works(&home, &shelf);
        assert!(coming::Note::open(&shelf.root, note.release).is_none() && shelf.stamps().unwrap().len() == 2);
    }
    /// Files don't come back when the index does, so the next look has to notice.
    #[test]
    fn a_list_that_went_before_the_change_was_taken_back_is_forgotten() {
        let t = Temp::new();
        let (home, shelf) = one(&t);
        let ((note, _, first), (_, _, stuck)) = (listed(&shelf, 2), listed(&shelf, 3));
        fs::remove_dir(&first).unwrap();
        look(&shelf).unwrap();
        for n in [2, 3] {
            cbz(&shelf.root.join(format!("Mine {n}.cbz")), n, None);
            look(&shelf).unwrap();
        }
        assert!(sign::refresh(&shelf, &home).is_err());
        let at = note.at(&shelf.root);
        assert!(!at.exists() && shelf.stamps().unwrap().contains_key(&at));
        fs::remove_dir(&stuck).unwrap();
        works(&home, &shelf);
        assert!(!shelf.stamps().unwrap().contains_key(&at));
    }
    #[test]
    fn a_crash_takes_the_change_back() {
        let t = Temp::new();
        let (home, shelf) = one(&t);
        let crash = catch_unwind(AssertUnwindSafe(|| {
            let _change = shelf.begin().unwrap();
            shelf.set("half", "1").unwrap();
            panic!("on purpose");
        }));
        assert!(crash.is_err() && shelf.own("half").unwrap().is_none());
        works(&home, &shelf);
    }
}
