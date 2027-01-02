//! The publisher's signed note stays beside the app it's about, and everything it says is checked again each time that
//! matters. The journal only says how far an update got. Nobody signed it, so nothing is let in because it says so.
use crate::{
    Mine, R, TARGET,
    place::{Place, about, seal},
};
use ferry_renewal::{Build, Channel, Journal, Version, Want, accept};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// The most a signed note may be, whoever it comes from.
pub(crate) const MOST: u64 = 64 << 10;
const NOTE: &str = "build.json";

/// What the publisher promises about one build, and the signed bytes it was read from.
#[derive(Clone, Debug)]
pub struct Promise {
    /// What it says.
    pub build: Build,
    /// What was signed.
    pub raw: Vec<u8>,
}

impl Place {
    /// Keeps what the publisher signed, for every later check.
    pub(crate) fn keep_note(&self, promise: &Promise) -> R<()> {
        self.put(NOTE, &promise.raw)
    }
    pub(crate) fn drop_note(&self) {
        drop(fs::remove_file(self.dir.join(NOTE)));
    }
    fn note(&self) -> Option<Vec<u8>> {
        let mut raw = vec![];
        File::open(self.dir.join(NOTE)).ok()?.take(MOST).read_to_end(&mut raw).ok()?;
        Some(raw)
    }
    /// Whether the app that's waiting may take this one's place: the publisher signed a note about exactly that app, with
    /// the key this one carries, and it's a newer one for this channel and computer. Whether all of its files are there
    /// takes longer, and is asked separately.
    pub(crate) fn may_go_in(&self, journal: &Journal, channel: Option<Channel>) -> bool {
        let fits = || {
            let (raw, mine) = (self.note()?, Mine::of(&self.app));
            let want = Want {
                key: mine.key,
                mine: Version::read(&mine.called)?,
                channel: channel?,
                target: TARGET,
                failed: &journal.failed,
            };
            let build = accept(&raw, &want).ok()?;
            let [_, version] = &journal.to;
            (build.version == *version && follows(&self.app, &self.beside(), &build)).then_some(())
        };
        fits().is_some()
    }
    /// Whether the app that was kept may come back. Nobody signs "this one is older", so this asks for a real update from
    /// it: the one in place is what the publisher's note is about, and that note would have let it replace the one that
    /// was kept. Which one was kept is only known from the journal.
    pub(crate) fn may_come_back(&self, journal: &Journal) -> bool {
        let fits = || {
            let (raw, kept) = (self.note()?, Mine::of(&self.beside()));
            let [_, version] = &journal.to;
            let channel = Version::read(version)?.channel();
            let mine = Version::read(&kept.called)?;
            let want = Want { key: Mine::of(&self.app).key, mine, channel, target: TARGET, failed: &[] };
            let build = accept(&raw, &want).ok()?;
            let [print, called] = &journal.from;
            let same = seal(&self.beside())?.print == *print && kept.called == *called;
            (same && build.version == *version && follows(&self.beside(), &self.app, &build)).then_some(())
        };
        fits().is_some()
    }
}

/// Where Ferry's own things are, beside which it writes down what you chose about updates.
pub(crate) static OWN: OnceLock<PathBuf> = OnceLock::new();
/// Said once, as the app opens.
pub(crate) fn own(at: &str) {
    drop(OWN.set(at.into()));
}
/// The channel you last took an update from. Nobody has chosen one until then, and nothing goes in.
pub(crate) fn chosen() -> Option<Channel> {
    Channel::read(fs::read_to_string(OWN.get()?.with_extension("channel")).ok()?.trim())
}
pub(crate) fn choose(channel: Channel) -> R<()> {
    let own = OWN.get().ok_or("Ferry can’t write down which channel you chose")?;
    let (to, part) = (own.with_extension("channel"), own.with_extension("channel.part"));
    fs::create_dir_all(own.parent().ok_or("Ferry can’t tell where its own files are")?)?;
    fs::write(&part, channel.to_string())?;
    Ok(fs::rename(&part, &to)?)
}
/// Whether `new` is the app this build is about, and the same app from the same makers as `old`.
pub(crate) fn follows(old: &Path, new: &Path, build: &Build) -> bool {
    let (Some(mine), Some(theirs)) = (seal(old), seal(new)) else { return false };
    theirs.print == build.app
        && theirs.print != mine.print
        && theirs.id == mine.id
        // Once Apple knows who signs Ferry, nobody else's can follow it.
        && (mine.team.is_none() || theirs.team == mine.team)
        && about(new, "FerryVersion").as_deref() == Some(&build.version)
        // One with another key couldn't be checked against this note any more, and there'd be no way back from it.
        && Mine::of(new).key == Mine::of(old).key
}

#[cfg(test)]
mod tests {
    use super::{Channel, choose, chosen, own};

    #[test]
    fn the_last_channel_you_chose_is_the_one_that_counts() {
        let dir = std::env::temp_dir().join(format!("ferry-renew-note-{}", std::process::id()));
        assert!(chosen().is_none() && choose(Channel::Edge).is_err(), "it doesn't know where yet");
        own(&dir.join("new/ferry-update").to_string_lossy());
        assert_eq!(chosen(), None);
        for channel in [Channel::Edge, Channel::Stable] {
            assert!(choose(channel).is_ok());
            assert_eq!(chosen(), Some(channel));
        }
        assert!(std::fs::remove_dir_all(dir).is_ok());
    }
}
