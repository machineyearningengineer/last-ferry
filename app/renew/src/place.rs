//! Where an app is, and the folder beside it where the other one waits. Everything about an update is kept there, on the
//! same disk, so nothing in your library or your settings is part of it.
use crate::R;
use ferry_renewal::{Journal, Phase, Step};
use ferry_running::running;
use rustix::fs::{CWD, FlockOperation, RenameFlags, flock, renameat_with};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const JOURNAL: &str = "journal.json";
const ROOM: &str = "room";
const GIVEN_UP: &str = "given-up";

/// One app, and the folder beside it.
#[derive(Clone, Debug)]
pub struct Place {
    /// `/Applications/Ferry.app`
    pub app: PathBuf,
    /// `/Applications/.Ferry.app.update`
    pub dir: PathBuf,
}
/// What its signature covers, which no two builds share, and who made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seal {
    /// The fingerprint of everything in it.
    pub print: String,
    /// `page.lastferry.app`
    pub id: String,
    /// Apple's name for whoever signed it, if Apple knows them.
    pub team: Option<String>,
}
/// Nobody else changes anything here until this is dropped. If its owner dies, the system lets go of it.
#[derive(Debug)]
pub struct Lock(#[allow(dead_code)] File);

impl Place {
    /// The app at this path.
    pub fn new(app: &Path) -> R<Place> {
        let (Some(name), Some(parent)) = (app.file_name().and_then(OsStr::to_str), app.parent()) else {
            return Err("Ferry can’t tell where it is".into());
        };
        Ok(Place { app: app.into(), dir: parent.join(format!(".{name}.update")) })
    }
    /// The app this program is part of.
    pub fn mine() -> R<Place> {
        let me = std::env::current_exe()?;
        let app = me.ancestors().find(|at| at.extension() == Some(OsStr::new("app")));
        Place::new(app.ok_or("This Ferry isn’t an app")?)
    }
    /// The other app: first the new one, and the old one once they've changed places.
    pub fn beside(&self) -> PathBuf {
        self.dir.join("other")
    }
    pub(crate) fn arriving(&self) -> PathBuf {
        self.dir.join("arriving")
    }
    /// Why nothing can be put here, if it can't.
    pub fn stuck(&self) -> Option<&'static str> {
        if self.app.components().any(|part| part.as_os_str() == "AppTranslocation") {
            return Some("Move Ferry to your Applications folder first, then open it from there");
        }
        let free = self.app.parent().is_some_and(|dir| rustix::fs::access(dir, rustix::fs::Access::WRITE_OK).is_ok())
            && rustix::fs::access(&self.app, rustix::fs::Access::WRITE_OK).is_ok();
        (!free).then_some("Ferry can’t change the folder it’s in. Move it to a folder of your own")
    }
    /// Makes the folder, if it's really ours to use.
    pub fn prepare(&self) -> R<()> {
        if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&self.dir)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        if self.ours() { Ok(()) } else { Err("Something else is in the way of the update".into()) }
    }
    /// A real folder that only we can write to. A link or somebody else's folder could lead anywhere.
    fn ours(&self) -> bool {
        let Ok(it) = fs::symlink_metadata(&self.dir) else { return false };
        it.is_dir() && it.uid() == rustix::process::geteuid().as_raw() && it.mode() & 0o022 == 0
    }
    /// Waits this long for anybody else to finish. Nothing, if they don't.
    pub fn lock(&self, wait: Duration) -> Option<Lock> {
        let until = Instant::now() + wait;
        if !self.ours() {
            return None;
        }
        let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(self.dir.join("lock"));
        let file = file.ok()?;
        while flock(&file, FlockOperation::NonBlockingLockExclusive).is_err() {
            if Instant::now() >= until {
                return None;
            }
            thread::sleep(Duration::from_millis(50));
        }
        Some(Lock(file))
    }
    /// What was written down about the last update.
    pub fn read(&self) -> Option<Journal> {
        let mut raw = vec![];
        let file = self.ours().then(|| File::open(self.dir.join(JOURNAL)).ok())??;
        file.take(100_000).read_to_end(&mut raw).ok()?;
        let mut journal = Journal::read(&raw)?;
        let over = matches!(journal.phase, Phase::Good | Phase::Returned | Phase::Returning);
        if !over && self.dir.join(GIVEN_UP).exists() {
            journal.took(Step::GoBack);
        }
        Some(journal)
    }
    /// Keeps some room, so that the old one can come back even if the disk fills up in the meantime.
    pub(crate) fn save_room(&self) -> R<()> {
        drop(fs::remove_file(self.dir.join(GIVEN_UP)));
        Ok(fs::write(self.dir.join(ROOM), vec![7; 8 << 20])?)
    }
    /// The new one works, so there's nothing to keep room for.
    pub(crate) fn settle(&self) {
        drop(fs::remove_file(self.dir.join(ROOM)));
    }
    /// This version isn't tried again. That's said without the journal, which may not fit.
    pub(crate) fn give_up(&self) {
        self.settle();
        drop(File::create(self.dir.join(GIVEN_UP)));
    }
    /// Writes it down so that a power cut leaves either this or what was there before.
    pub fn write(&self, journal: &Journal) -> R<()> {
        self.put(JOURNAL, &journal.write().ok_or("the update can’t be written down")?)
    }
    pub(crate) fn put(&self, name: &str, raw: &[u8]) -> R<()> {
        let part = self.dir.join("journal.part");
        let put = || -> R<()> {
            let mut file = OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&part)?;
            file.write_all(raw)?;
            file.sync_all()?;
            fs::rename(&part, self.dir.join(name))?;
            sync(&self.dir)
        };
        put().inspect_err(|_| drop(fs::remove_file(&part)))
    }
    /// Both apps change places in one move. There's never a moment with no app.
    pub fn exchange(&self) -> R<()> {
        let mut tries = 0;
        // On a full disk, room that was just given back takes a moment to arrive.
        while let Err(e) = exchange(&self.app, &self.beside()) {
            tries += 1;
            if tries > 50 || e.kind() != std::io::ErrorKind::StorageFull {
                return Err(e.into());
            }
            thread::sleep(Duration::from_millis(100));
        }
        // They've moved, whatever this says.
        drop(sync(&self.dir));
        drop(self.app.parent().map(sync));
        Ok(())
    }
    /// Whether this program of the app's is running, apart from in whoever asks. Everybody's are counted, not just yours,
    /// and so is one that was opened before the two changed places.
    pub fn open_elsewhere(&self, program: &Path) -> R<bool> {
        let file = |at: &Path| fs::metadata(at).ok().map(|it| (it.dev(), it.ino()));
        let here = file(&self.app.join(program)).ok_or("This Ferry isn’t where it was")?;
        let other = file(&self.beside().join(program));
        let all = running().ok_or("The system didn’t say which programs are open")?;
        let me = std::process::id();
        Ok(all
            .iter()
            .filter(|(who, _)| *who != me)
            .filter_map(|(_, at)| file(at))
            .any(|it| it == here || Some(it) == other))
    }
    /// The new one was damaged while it waited. It goes, so that it can be fetched again. What failed before is still known.
    pub(crate) fn throw_away(&self) -> R<()> {
        let Some(mut journal) = self.read() else { return Ok(()) };
        journal.took(Step::Forget);
        // Giving the room back first leaves some to write this down.
        self.settle();
        self.write(&journal)?;
        self.drop_note();
        Ok(fs::remove_dir_all(self.beside())?)
    }
    /// Which app is where.
    pub fn seals(&self) -> [Option<Seal>; 2] {
        [seal(&self.app), seal(&self.beside())]
    }
}

pub(crate) fn exchange(one: &Path, two: &Path) -> std::io::Result<()> {
    Ok(renameat_with(CWD, one, CWD, two, RenameFlags::EXCHANGE)?)
}
/// Puts a folder's own changes on the disk. Some shared disks can't, and then there's nothing more to do.
fn sync(dir: &Path) -> R<()> {
    let file = File::open(dir)?;
    match file.sync_all() {
        Err(e) if !matches!(e.kind(), std::io::ErrorKind::StorageFull) => Ok(rustix::fs::fsync(&file)?),
        other => Ok(other?),
    }
}
/// Runs one of the system's own tools, and says what it said.
pub(crate) fn tool(path: &str, args: &[&OsStr]) -> Option<String> {
    let done =
        Command::new(path).args(args).env_clear().env("LC_ALL", "en_US.UTF-8").stdin(Stdio::null()).output().ok()?;
    let all = [done.stdout, done.stderr].concat();
    done.status.success().then(|| String::from_utf8_lossy(&all).into_owned())
}
/// Who an app says it is. This doesn't check that the rest of it is there.
pub fn seal(app: &Path) -> Option<Seal> {
    let said = tool("/usr/bin/codesign", &["-dvvv".as_ref(), app.as_ref()])?;
    let field = |name: &str| said.lines().find_map(|line| line.strip_prefix(name)).map(String::from);
    let team = field("TeamIdentifier=").filter(|team| team != "not set");
    Some(Seal { print: field("CDHash=")?, id: field("Identifier=")?, team })
}
/// Whether every file in it is what its signature covers, and all of them are there.
pub fn whole(app: &Path) -> bool {
    tool("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), app.as_ref()]).is_some()
}
/// One line of an app's own description.
pub fn about(app: &Path, key: &str) -> Option<String> {
    let list = app.join("Contents/Info.plist");
    let said = tool(
        "/usr/bin/plutil",
        &["-extract".as_ref(), key.as_ref(), "raw".as_ref(), "-o".as_ref(), "-".as_ref(), list.as_ref()],
    )?;
    Some(said.trim_end().to_string()).filter(|s| !s.is_empty())
}
