//! What a shelf remembers about itself. What you chose is kept beside the index, because the index is thrown away whenever
//! a new version of Ferry wants another shape, and an update mustn't start sharing again after you paused it.
use super::{R, Shelf, db, way};
use ferry_core::Print;
use rusqlite::params;
use std::{
    fs,
    os::unix::ffi::OsStrExt,
    path::Path,
    time::{Duration, SystemTime},
};

/// The number of the last list you signed is here too, so it never goes back.
const CHOICES: [&str; 14] = [
    "bring",
    "called",
    "complete note",
    "kind",
    "limit",
    "name",
    "notes",
    "number",
    "paused",
    "public",
    "script",
    "shelf id",
    "sites",
    "undo",
];
/// Which version a chapter of yours is counts too. If that were forgotten, a fix would look like something new. So does a
/// publisher's seal that a file lost, or what you changed would look like yours alone, what people are called, and which
/// comics on a server you kept, or what you remember one there as. So does which chapter KOReader has, and where it was,
/// and which number a chapter has in Mihon. And so does what was here once, or what you deleted would come back by itself.
fn chosen(name: &str) -> bool {
    CHOICES.contains(&name)
        || ["came ", "fix ", "heard ", "kept ", "kosync ", "mihon ", "seal ", "details ", "story "]
            .iter()
            .any(|kind| name.starts_with(kind))
}
/// Long enough that nobody is still going back and forth between two versions.
const OLD: Duration = Duration::from_secs(30 * 86_400);

/// What a folder is known as in Ferry's home.
pub(crate) fn called(home: &Path, root: &Path) -> String {
    Print::of(way(home, root).as_os_str().as_bytes()).to_string().chars().take(16).collect()
}

impl Shelf {
    /// What this folder is known as in Ferry's home.
    pub(crate) fn folder(&self) -> &str {
        &self.called
    }
    /// Only the default or an explicit resume lets guests receive new replies.
    pub(crate) fn guest_pause(&self) -> R<bool> {
        Ok(!matches!(self.own("paused")?.as_deref(), None | Some("0")))
    }
    /// Which folder something is remembered for. Mihon doesn't notice when a folder moves and still says the old numbers, so
    /// those belong to them all. Two folders with a series in the same place can share them, because no number is used twice.
    fn whose(&self, name: &str) -> &str {
        if name.starts_with("mihon ") { "" } else { &self.called }
    }
    pub(crate) fn own(&self, name: &str) -> R<Option<String>> {
        if chosen(name) {
            let sql = "select value from yours.choice where shelf = ? and name = ?";
            return self.db.one(sql, [self.whose(name), name], |r| r.get(0));
        }
        self.db.one("select value from own where name = ?", [name], |r| r.get(0))
    }
    pub(crate) fn set(&self, name: &str, value: &str) -> R<()> {
        if chosen(name) {
            let sql = "insert or replace into yours.choice values(?, ?, ?)";
            return self.db.run(sql, params![self.whose(name), name, value]).map(drop);
        }
        self.db.run("insert or replace into own values(?, ?)", [name, value]).map(drop)
    }
    /// Every choice whose name starts like this, by the rest of its name. `start` ends in a space.
    pub(crate) fn own_under(&self, start: &str) -> R<Vec<(String, String)>> {
        let sql = "select name, value from yours.choice where shelf = ?1 and name > ?2 and name < ?3";
        let all = self.db.all(sql, params![self.called, start, format!("{}!", start.trim_end())], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        Ok(all.into_iter().filter_map(|(name, value)| Some((name.strip_prefix(start)?.to_owned(), value))).collect())
    }
    /// Changes it only if it's still `old`, so two who come at once can't both.
    pub(crate) fn swap(&self, name: &str, old: &str, new: &str) -> R<bool> {
        Ok(self.db.run("update own set value = ? where name = ? and value = ?", [new, name, old])? > 0)
    }
    /// Only for what isn't a choice. Those are changed, never forgotten.
    pub(crate) fn unset(&self, name: &str) -> R<()> {
        self.db.run("delete from own where name = ?", [name]).map(drop)
    }
    /// These groups of keys all end their prefix with a space. The next byte, !,
    /// bounds an indexed range without scanning unrelated settings.
    pub(crate) fn unset_all(&self, start: &str) -> R<()> {
        let stem = start.strip_suffix(' ').ok_or("Expected a group of shelf settings")?;
        self.db.run("delete from own where name >= ? and name < ?", [start, &format!("{stem}!")]).map(drop)
    }
    /// The pages in a list that somebody else signed, if you had them already when it was read.
    pub(crate) fn twin(&self, release: &Print) -> R<Option<Print>> {
        Ok(self.own(&format!("same {release}"))?.and_then(|same| Print::read(&same)))
    }
    pub(crate) fn set_twin(&self, release: &Print, same: &Print) -> R<()> {
        self.set(&format!("same {release}"), &same.to_string())
    }
    /// All those lists for the same pages.
    pub(crate) fn twins(&self, same: &Print) -> R<Vec<Print>> {
        let sql = "select name, value from own where name > 'same ' and name < 'same!'";
        let all = self.db.all(sql, [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let same = same.to_string();
        let ours = all.into_iter().filter(|(_, pages)| *pages == same);
        Ok(ours.filter_map(|(name, _)| Print::read(name.strip_prefix("same ")?)).collect())
    }
}

/// Deletes indexes that other versions of Ferry made, once nothing has used them for a month. Everything in them can be
/// read from the folder again.
pub(crate) fn clear_old(home: &Path) -> R<()> {
    let hex = |text: &str, n| text.len() == n && text.bytes().all(|b| b.is_ascii_hexdigit());
    for e in fs::read_dir(home)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some((shelf, shape)) = name.strip_suffix(".db").and_then(|n| n.split_once('-')) else { continue };
        if !hex(shelf, 16) || !hex(shape, 8) || shape == db::shape() {
            continue;
        }
        let all = ["", "-wal", "-shm"].map(|end| home.join(format!("{name}{end}")));
        let age = |at| SystemTime::now().duration_since(fs::metadata(at).ok()?.modified().ok()?).ok();
        // The index goes last, so being stopped here never leaves the others with nothing to belong to.
        if all.iter().filter(|at| at.exists()).all(|at| age(at).is_some_and(|age| age > OLD)) {
            all.iter().rev().filter(|at| at.exists()).try_for_each(fs::remove_file)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::{super::tests::Temp, *};
    use std::{collections::BTreeSet, fs::File};

    #[test]
    fn a_folder_that_moved_keeps_the_numbers_mihon_has_and_nothing_else() -> R<()> {
        let t = Temp::new();
        let (old, new) = (Shelf::open(&t.0, Path::new("/one"))?, Shelf::open(&t.0, Path::new("/two"))?);
        for name in ["mihon 01", "paused"] {
            old.set(name, "1")?;
        }
        assert_eq!((new.own("mihon 01")?.as_deref(), new.own("paused")?), (Some("1"), None));
        Ok(())
    }
    #[test]
    fn clearing_a_group_leaves_neighbouring_settings_alone() -> R<()> {
        let home = std::env::temp_dir().join(format!("ferry-settings-{}", getrandom::u64()?));
        fs::create_dir(&home)?;
        let shelf = Shelf::open(&home, &home.join("books"))?;
        for n in 0..80 {
            shelf.set(&format!("other {n}"), "kept")?;
        }
        for key in ["offer x", "offer x ", "offer x chapter", "offer x!", "offer y chapter"] {
            shelf.set(key, "here")?;
        }
        shelf.unset_all("leaving ")?;
        shelf.unset_all("offer x ")?;
        for key in ["offer x ", "offer x chapter"] {
            assert!(shelf.own(key)?.is_none());
        }
        for key in ["offer x", "offer x!", "offer y chapter", "other 79"] {
            assert!(shelf.own(key)?.is_some());
        }
        drop(shelf);
        fs::remove_dir_all(home)?;
        Ok(())
    }

    #[test]
    fn an_update_forgets_nothing_you_chose() {
        let home = std::env::temp_dir().join(format!("ferry-own-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let (one, two) = (home.join("one"), home.join("two"));
        let at = home.join(format!("{}-{}.db", called(&home, &one), db::shape()));
        let shelf = Shelf::open(&home, &one).unwrap();
        assert!(!shelf.guest_pause().unwrap());
        shelf.set("paused", "unknown").unwrap();
        assert!(shelf.guest_pause().unwrap());
        shelf.set("paused", "0").unwrap();
        assert!(!shelf.guest_pause().unwrap());
        shelf.set("limit", "5").unwrap();
        shelf.set("paused", "1").unwrap();
        shelf.set("known", "1").unwrap();
        drop(shelf);
        let says = |shelf: &Shelf| ["paused", "limit", "known"].map(|name| shelf.own(name).unwrap());
        let some = |text: &str| Some(text.to_string());
        assert_eq!(says(&Shelf::open(&home, &one).unwrap()), [some("1"), some("5"), some("1")]);
        fs::remove_file(&at).unwrap();
        assert_eq!(says(&Shelf::open(&home, &one).unwrap()), [some("1"), some("5"), None], "the index was made again");
        assert_eq!(says(&Shelf::open(&home, &two).unwrap()), [None, None, None], "another folder is another shelf");

        // What other versions left behind goes after a month, and nothing else does.
        let make = |name: &str, days: u64| {
            let when = SystemTime::now() - Duration::from_secs(days * 86_400);
            File::create(home.join(name)).unwrap().set_modified(when).unwrap();
        };
        let names = || fs::read_dir(&home).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
        let before: BTreeSet<_> = names().collect();
        let old = "0123456789abcdef-01234567.db";
        for name in [old, &format!("{old}-wal"), "0123456789abcdef-76543210.db"] {
            make(name, 31);
        }
        make("0123456789abcdef-76543210.db-wal", 1); // somebody used that one yesterday
        make("0123456789abcdef-aaaaaaaa.db", 29);
        make("my notes-01234567.db", 400);
        make(&format!("0123456789abcdef-{}.db", db::shape()), 400);
        clear_old(&home).unwrap();
        let new: Vec<_> = names().filter(|name| !before.contains(name)).collect::<BTreeSet<_>>().into_iter().collect();
        let mut kept = vec![
            "0123456789abcdef-76543210.db".to_string(),
            "0123456789abcdef-76543210.db-wal".into(),
            "0123456789abcdef-aaaaaaaa.db".into(),
            "my notes-01234567.db".into(),
            format!("0123456789abcdef-{}.db", db::shape()),
        ];
        kept.sort();
        assert_eq!(new, kept);
        fs::remove_dir_all(&home).unwrap();
    }
}
