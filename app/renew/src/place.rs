//! Where an app is, and the folder beside it where the other one waits. Everything about an update is kept there, on the
//! same disk, so nothing in your library or your settings is part of it.
use crate::{R, stage};
use ferry_renewal::{Channel, Journal, Phase, Step, Version};
use rustix::fs::{CWD, FlockOperation, RenameFlags, flock, renameat_with};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const ROOM: &str = "room";
const GIVEN_UP: &str = "given-up";
/// The longest a path on a Mac can be.
const MOST_NOTE: u64 = 1024;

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
    fn journal(&self) -> PathBuf {
        self.dir.join("journal.json")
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
            && e.kind() != ErrorKind::AlreadyExists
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
        let file = self.ours().then(|| File::open(self.journal()).ok())??;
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
        let part = self.dir.join("journal.part");
        let raw = journal.write().ok_or("the update can’t be written down")?;
        let put = || -> R<()> {
            let mut file = OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&part)?;
            file.write_all(&raw)?;
            file.sync_all()?;
            fs::rename(&part, self.journal())?;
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
            if tries > 50 || e.kind() != ErrorKind::StorageFull {
                return Err(e.into());
            }
            thread::sleep(Duration::from_millis(100));
        }
        // They've moved, whatever this says.
        drop(sync(&self.dir));
        drop(self.app.parent().map(sync));
        Ok(())
    }
    /// Whether this program of the app's is running, apart from in whoever asks. Everybody's are counted, not just yours.
    pub fn open_elsewhere(&self, program: &Path) -> R<bool> {
        let at = self.app.join(program).canonicalize()?;
        let all = tool("/bin/ps", &["-axww", "-o", "pid=,stat=,comm="].map(OsStr::new)).ok_or("ps didn’t answer")?;
        let me = std::process::id().to_string();
        Ok(all.lines().any(|line| {
            let mut words = line.trim_start().splitn(2, ' ');
            let (who, rest) = (words.next().unwrap_or_default(), words.next().unwrap_or_default().trim_start());
            // One that has ended but hasn't been cleared away yet is a Z.
            let Some((state, path)) = rest.split_once(' ') else { return false };
            who != me && !state.starts_with('Z') && Path::new(path.trim_start()).canonicalize().is_ok_and(|it| it == at)
        }))
    }
    /// The new one was damaged while it waited. It goes, so that it can be fetched again. What failed before is still known.
    pub(crate) fn throw_away(&self) -> R<()> {
        let Some(mut journal) = self.read() else { return Ok(()) };
        journal.took(Step::Forget);
        self.write(&journal)?;
        self.settle();
        Ok(fs::remove_dir_all(self.beside())?)
    }
    /// The version that only needs a restart, if it's still the one that was checked. Once it's in, what's beside it is
    /// the one to go back to, even if the notes couldn't say so yet.
    pub fn waiting(&self) -> Option<String> {
        let journal = self.read()?;
        stage::waiting(&journal)?;
        let [here, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
        let fits = matches!(journal.next(here.as_deref(), beside.as_deref()), Step::Begin | Step::Exchange);
        let [_, version] = journal.to;
        fits.then_some(version)
    }
    /// Drops a waiting version that this channel doesn't take. You changed your mind before it went in.
    pub fn follow(&self, channel: Channel) -> R<()> {
        let unwanted = || self.waiting().is_some_and(|it| Version::read(&it).is_none_or(|it| !channel.takes(&it)));
        if !unwanted() {
            return Ok(());
        }
        let _held = self.lock(Duration::from_secs(2)).ok_or("Ferry is already busy with an update")?;
        // Somebody else may have finished with it in the meantime.
        if unwanted() { self.throw_away() } else { Ok(()) }
    }
    /// Brings the folder along when the app has been moved or renamed. `note` is where this app was last time, kept with
    /// everything else of yours, because an app that has moved can't tell where from.
    pub fn follow_app(&self, note: &Path) -> R<()> {
        let was = was(note);
        if let Some(old) = was.as_deref().filter(|was| *was != self.app) {
            self.bring(&Place::new(old)?)?;
        }
        if was.as_deref() != Some(&self.app) && self.ours() {
            // The first time Ferry opens, nothing of yours is there yet.
            note.parent().map_or(Ok(()), fs::create_dir_all)?;
            fs::write(note, self.app.as_os_str().as_bytes())?;
        }
        Ok(())
    }
    /// Takes over the folder of an app that isn't there any more, if that app was this one.
    fn bring(&self, old: &Place) -> R<()> {
        // One that's still there was copied, and the folder is its own.
        if !fs::symlink_metadata(&old.app).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
            return Ok(());
        }
        let Some(_held) = old.lock(Duration::ZERO) else { return Ok(()) };
        let (Some(journal), Some(me)) = (old.read(), seal(&self.app)) else { return Ok(()) };
        let ([from, _], [to, _]) = (&journal.from, &journal.to);
        if me.print != *from && me.print != *to {
            return Ok(());
        }
        let free = fs::symlink_metadata(&self.dir).is_err_and(|e| e.kind() == ErrorKind::NotFound);
        if free && fs::rename(&old.dir, &self.dir).is_ok() {
            return Ok(());
        }
        // It's on another disk, or there's one here already. An app that may still be needed stays, even there.
        if matches!(journal.phase, Phase::Staged | Phase::Good | Phase::Returned) {
            fs::remove_dir_all(&old.dir)?;
        }
        Ok(())
    }
    /// Which app is where.
    pub fn seals(&self) -> [Option<Seal>; 2] {
        [seal(&self.app), seal(&self.beside())]
    }
}

/// Where the app was, if this is a place an app could be.
fn was(note: &Path) -> Option<PathBuf> {
    let mut raw = vec![];
    File::open(note).ok()?.take(MOST_NOTE + 1).read_to_end(&mut raw).ok()?;
    let at = PathBuf::from(OsString::from_vec(raw));
    let plain = at.components().all(|part| matches!(part, Component::RootDir | Component::Normal(_)));
    let fits = at.as_os_str().len() as u64 <= MOST_NOTE && at.is_absolute() && plain;
    (fits && at.extension() == Some(OsStr::new("app"))).then_some(at)
}
pub(crate) fn exchange(one: &Path, two: &Path) -> std::io::Result<()> {
    Ok(renameat_with(CWD, one, CWD, two, RenameFlags::EXCHANGE)?)
}
/// Puts a folder's own changes on the disk. Some shared disks can't, and then there's nothing more to do.
fn sync(dir: &Path) -> R<()> {
    let file = File::open(dir)?;
    match file.sync_all() {
        Err(e) if !matches!(e.kind(), ErrorKind::StorageFull) => Ok(rustix::fs::fsync(&file)?),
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
