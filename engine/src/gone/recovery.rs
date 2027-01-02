//! Stop at the boundary between a file move and the commit that acknowledges it.
use super::{tests::comic, *};
use crate::shelf::Fact;
use std::{sync::mpsc, thread, time::Duration};

struct Books {
    home: PathBuf,
    root: PathBuf,
    all: Vec<(Print, String)>,
}
impl Drop for Books {
    fn drop(&mut self) {
        fs::remove_dir_all(self.root.parent().unwrap()).unwrap();
    }
}
impl Books {
    fn new(n: u8) -> Self {
        let base = std::env::temp_dir().join(format!("ferry-recovery-{}", getrandom::u64().unwrap()));
        fs::create_dir(&base).unwrap();
        let (home, root) = (base.join("home"), base.join("books"));
        fs::create_dir(&root).unwrap();
        for i in 0..n {
            fs::write(root.join(format!("{i}.cbz")), comic(i)).unwrap();
        }
        let shelf = Shelf::open(&home, &root).unwrap();
        scan::scan(&shelf, Look::New, None).unwrap();
        sign::refresh(&shelf, &home).unwrap();
        let all: Vec<_> = shelf.works(&[], 200).unwrap().into_iter().map(|w| (w.same().unwrap(), w.title)).collect();
        assert_eq!(all.len(), usize::from(n));
        shelf.say_gone(&all).unwrap();
        Self { home, root, all }
    }
    fn open(&self) -> Shelf {
        Shelf::open(&self.home, &self.root).unwrap()
    }
    fn undo(&self, shelf: &Shelf) {
        shelf.say_gone(&self.all.iter().map(|w| (w.0, String::new())).collect::<Vec<_>>()).unwrap();
    }
    fn check(&self, shelf: &Shelf) {
        assert!(shelf.to_move().unwrap().is_empty());
        assert!(shelf.own(RESCAN).unwrap().is_none());
        assert_eq!(shelf.stamps().unwrap().len(), self.all.len());
        assert!(everything(&self.root).is_empty());
        for i in 0..self.all.len() {
            assert_eq!(fs::read(self.root.join(format!("{i}.cbz"))).unwrap(), comic(i as u8));
        }
    }
}

#[test]
fn undo_arrives_between_manifest_and_rename() {
    let books = Books::new(1);
    let shelf = books.open();
    let same = books.all[0].0;
    let guard = turn(&books.root).unwrap();
    let version = shelf.move_version(&same).unwrap();
    let dir = place(&books.root, &same);
    Kept { days: 0, day: today(), was: vec!["0.cbz".into()] }.write(&dir).unwrap();
    let (send, recv) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            let other = books.open();
            books.undo(&other);
            assert!(matches!(fs::File::open(&books.root).unwrap().try_lock(), Err(fs::TryLockError::WouldBlock)));
            send.send(()).unwrap();
            settle(&other).unwrap();
            send.send(()).unwrap();
        });
        recv.recv_timeout(Duration::from_secs(10)).unwrap();
        let files = put(&shelf, &same).unwrap();
        shelf.record_moves(&[Moved { same, version, files }]).unwrap();
        assert_eq!(shelf.to_move().unwrap(), [same]);
        drop(guard);
        recv.recv_timeout(Duration::from_secs(10)).unwrap();
    });
    books.check(&shelf);
}

#[test]
fn remove_undo_remove_and_equal_time_sync_keep_the_new_request() {
    let books = Books::new(1);
    let shelf = books.open();
    let other = books.open();
    let same = books.all[0].0;
    let version = shelf.move_version(&same).unwrap();
    let files = put(&shelf, &same).unwrap();
    books.undo(&other);
    let at = other.say_gone(&books.all).unwrap();
    shelf.record_moves(&[Moved { same, version, files }]).unwrap();
    assert_eq!(shelf.to_move().unwrap(), [same]);
    let version = shelf.move_version(&same).unwrap();
    let files = put(&shelf, &same).unwrap();
    let later = Fact { about: same.as_bytes().into(), what: "gone".into(), spot: 0, value: "zzz".into(), at };
    assert_eq!(other.hear(&[later]).unwrap(), 1);
    shelf.record_moves(&[Moved { same, version, files }]).unwrap();
    assert_eq!(shelf.to_move().unwrap(), [same]);
    settle(&shelf).unwrap();
    assert!(shelf.stamps().unwrap().is_empty());
    books.undo(&other);
    settle(&shelf).unwrap();
    books.check(&shelf);
}

#[test]
fn restart_after_restoring_a_whole_batch_still_indexes_it() {
    let books = Books::new(128);
    let shelf = books.open();
    settle(&shelf).unwrap();
    books.undo(&shelf);
    for (same, _) in &books.all {
        back(&shelf, same).unwrap();
    }
    assert_eq!(shelf.to_move().unwrap().len(), BATCH);
    assert!(shelf.stamps().unwrap().is_empty());
    drop(shelf);
    let shelf = books.open();
    settle(&shelf).unwrap();
    books.check(&shelf);
}

#[test]
fn restart_after_seventy_moves_reuses_each_slot_and_undo_restores_every_byte() {
    let books = Books::new(130);
    let shelf = books.open();
    for same in shelf.to_move().unwrap().iter().take(70) {
        put(&shelf, same).unwrap();
    }
    drop(shelf);
    let shelf = books.open();
    settle(&shelf).unwrap();
    assert!(shelf.to_move().unwrap().is_empty() && shelf.stamps().unwrap().is_empty());
    for (same, _) in &books.all {
        let dir = place(&books.root, same);
        let kept = Kept::read(&dir).unwrap();
        assert_eq!(kept.was.len(), 1);
        assert_eq!(kept.files(&dir).unwrap().len(), 1);
    }
    books.undo(&shelf);
    settle(&shelf).unwrap();
    sign::refresh(&shelf, &books.home).unwrap();
    books.check(&shelf);
    assert_eq!(shelf.works(&[], 200).unwrap().len(), 130);
}

#[test]
fn failed_scan_is_retried_even_after_acknowledging_the_restore() {
    let books = Books::new(1);
    let shelf = books.open();
    settle(&shelf).unwrap();
    books.undo(&shelf);
    let same = books.all[0].0;
    let version = shelf.move_version(&same).unwrap();
    back(&shelf, &same).unwrap();
    shelf.record_moves(&[Moved { same, version, files: vec![] }]).unwrap();
    let away = books.root.with_file_name("unplugged");
    fs::rename(&books.root, &away).unwrap();
    assert!(rescan(&shelf).is_err());
    assert!(shelf.own(RESCAN).unwrap().is_some() && shelf.to_move().unwrap().is_empty());
    drop(shelf);
    fs::rename(away, &books.root).unwrap();
    let shelf = books.open();
    settle(&shelf).unwrap();
    books.check(&shelf);
}

#[test]
fn cleanup_never_sweeps_up_late_files_or_replacements() {
    let books = Books::new(1);
    let dir = books.root.join("trash/nested");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("original");
    fs::write(&path, b"old").unwrap();
    let plan = Discard::read(&books.root.join("trash")).unwrap();
    fs::write(dir.join("new"), b"later").unwrap();
    assert!(plan.remove().is_err());
    assert_eq!(fs::read(dir.join("new")).unwrap(), b"later");
    let plan = Discard::read(&dir).unwrap();
    fs::write(dir.join("new"), b"replacement").unwrap();
    assert!(plan.remove().is_err());
    assert_eq!(fs::read(dir.join("new")).unwrap(), b"replacement");
}

#[test]
fn a_same_size_replacement_is_never_taken_for_the_old_file() {
    let books = Books::new(1);
    let shelf = books.open();
    let at = books.root.join("0.cbz");
    let other = books.root.join("other");
    fs::write(&other, comic(5)).unwrap();
    fs::rename(&other, &at).unwrap();
    assert!(settle(&shelf).is_err());
    assert_eq!(fs::read(at).unwrap(), comic(5));
    assert_eq!(shelf.to_move().unwrap(), [books.all[0].0]);
}

#[test]
fn a_late_file_in_the_hidden_folder_survives_and_restored_files_are_indexed() {
    let books = Books::new(1);
    let shelf = books.open();
    settle(&shelf).unwrap();
    let dir = place(&books.root, &books.all[0].0);
    let late = dir.join("1");
    fs::write(&late, b"arrived after the manifest").unwrap();
    books.undo(&shelf);
    assert!(settle(&shelf).is_err());
    assert_eq!(fs::read(&late).unwrap(), b"arrived after the manifest");
    assert_eq!(shelf.stamps().unwrap().len(), 1);
    assert_eq!(shelf.to_move().unwrap(), [books.all[0].0]);
    fs::remove_file(late).unwrap();
    settle(&shelf).unwrap();
    books.check(&shelf);
}

#[test]
fn undo_with_a_lost_or_unreadable_manifest_is_retryable() -> R<()> {
    for damaged in [false, true] {
        let books = Books::new(1);
        let shelf = books.open();
        let same = books.all[0].0;
        settle(&shelf)?;
        let dir = place(&books.root, &same);
        let manifest = dir.join("about.json");
        let original = fs::read(&manifest)?;
        fs::remove_file(&manifest)?;
        if damaged {
            fs::write(&manifest, b"{")?;
        }
        let id = shelf.move_version(&same)?.unwrap().0;
        let told = json!({"id": id.to_string()});
        let ask = Asked { folder: &books.root, home: &books.home, told: told.as_object().unwrap(), say: &|_| {} };
        assert!(undo(&ask).is_err(), "a hidden chapter was reported as restored");
        assert_eq!(fs::read(dir.join("0"))?, comic(0));
        assert_eq!(shelf.removal(id)?.len(), 1);
        fs::write(manifest, original)?;
        assert_eq!(undo(&ask)?.data["back"], 1);
        books.check(&ask.shelf()?);
    }
    Ok(())
}

#[test]
fn a_manifest_without_a_local_copy_does_not_count_as_restored() -> R<()> {
    let books = Books::new(1);
    let shelf = books.open();
    let same = books.all[0].0;
    settle(&shelf)?;
    fs::remove_file(place(&books.root, &same).join("0"))?;
    let id = shelf.move_version(&same)?.unwrap().0;
    let told = json!({"id": id.to_string()});
    let ask = Asked { folder: &books.root, home: &books.home, told: told.as_object().unwrap(), say: &|_| {} };
    assert_eq!(undo(&ask)?.data, json!({"back": 0, "elsewhere": 1}));
    Ok(())
}

/// This device has nothing to put back, and the other one's list is the same as when this one skipped it there.
#[test]
fn an_undo_reads_the_other_devices_lists_again() -> R<()> {
    let books = Books::new(1);
    let shelf = books.open();
    settle(&shelf)?;
    fs::remove_dir_all(books.root.join(PLACE))?;
    shelf.set("follow cabin", "the same list")?;
    assert!(!settle(&shelf)? && shelf.own("follow cabin")?.is_some());
    books.undo(&shelf);
    assert!(!settle(&shelf)? && shelf.own("follow cabin")?.is_none());
    Ok(())
}
