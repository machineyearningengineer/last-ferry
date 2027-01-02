//! The publisher's signed note stays beside the app it's about, and everything it says is checked again each time that
//! matters. The journal only says how far an update got. Nobody signed it, so nothing is let in because it says so.
use crate::{
    Mine, R, TARGET,
    place::Place,
    seal::{Look, Seal, about, is, real, seal},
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
    /// Which app may take this one's place, if that's the one that's waiting: the publisher signed a note about exactly
    /// that app, with the key this one carries, and it's a newer one for this channel and computer.
    pub(crate) fn may_go_in(&self, journal: &Journal, channel: Option<Channel>, look: Look) -> Option<Seal> {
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
        let fits = build.version == *version && self.ours();
        fits.then(|| follows(&self.app, &self.beside(), &build, look)).flatten()
    }
    /// Which app may come back, if that's the one that was kept. Nobody signs "this one is older", so this asks for a real
    /// update from it: the one in place is what the publisher's note is about, and that note would have let it replace the
    /// one that was kept. Which one was kept is only known from the journal.
    pub(crate) fn may_come_back(&self, journal: &Journal, look: Look) -> Option<Seal> {
        let (raw, old) = (self.note()?, self.beside());
        let (kept, here) = (Mine::of(&old), Mine::of(&self.app));
        let [_, version] = &journal.to;
        let channel = Version::read(version)?.channel();
        let want = Want { key: here.key, mine: Version::read(&kept.called)?, channel, target: TARGET, failed: &[] };
        let build = accept(&raw, &want).ok()?;
        // The one in place may be damaged, and that may be why it doesn't start. So it only has to say who it is.
        let (Seal { print: now, id, team }, before) = (seal(&self.app)?, seal(&old)?);
        let [print, called] = &journal.from;
        let back = Seal { print: print.clone(), id, team: before.team };
        let fits = now == build.app
            && *print != now
            && build.version == *version
            && here.called == *version
            && kept.called == *called
            && kept.key == here.key
            && (back.team.is_none() || back.team == team)
            && self.ours()
            && real(&self.app);
        (fits && is(&old, &back, look)).then_some(back)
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
/// The app this build is about, if that's what `new` is and it's the same app from the same makers as `old`.
pub(crate) fn follows(old: &Path, new: &Path, build: &Build, look: Look) -> Option<Seal> {
    let mine = seal(old)?;
    // Once Apple knows who signs Ferry, nobody else's can follow it.
    let next = Seal { print: build.app.clone(), ..mine.clone() };
    let fits = next.print != mine.print
        && real(old)
        && is(new, &next, look)
        && about(new, "FerryVersion").as_deref() == Some(&build.version)
        // One with another key couldn't be checked against this note any more, and there'd be no way back from it.
        && Mine::of(new).key == Mine::of(old).key;
    fits.then_some(next)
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
