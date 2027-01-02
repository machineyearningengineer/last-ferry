//! How the app that's being tried tells the helper that it has started. The helper opens the app with one end of a socket
//! where its keyboard would be, and the app writes one letter for each thing it has to say. A file would need room on the
//! disk and a folder that can be written to, and a good version must never lose its place for want of either.
//!
//! A helper from one version listens to an app from another, so these letters never change what they mean.
use crate::R;
use std::{
    fs::File,
    io::{self, Read, Write, stdin},
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::{fs::FileTypeExt, net::UnixStream},
    },
    process::Stdio,
    thread,
    time::Duration,
};

/// How long to listen at a time.
const PAUSE: Duration = Duration::from_millis(50);

/// What an app says.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Word {
    /// It runs.
    Begun = b'b' as isize,
    /// Its window is there.
    Ready = b'r' as isize,
}

/// The helper's end, and what it has heard so far.
#[derive(Debug)]
pub(crate) struct Line {
    from: UnixStream,
    pub(crate) begun: bool,
    pub(crate) ready: bool,
}
impl Line {
    /// A new line, and the end of it that the app gets.
    pub(crate) fn new() -> R<(Line, Stdio)> {
        let (from, to) = UnixStream::pair()?;
        from.set_read_timeout(Some(PAUSE))?;
        Ok((Line { from, begun: false, ready: false }, Stdio::from(OwnedFd::from(to))))
    }
    /// Listens for a moment.
    pub(crate) fn listen(&mut self) {
        let mut some = [0; 16];
        match self.from.read(&mut some) {
            // The other end is closed, so there's nothing left to wait for.
            Ok(0) => thread::sleep(PAUSE),
            Ok(n) => some.iter().take(n).for_each(|letter| match letter {
                b'b' => self.begun = true,
                b'r' => (self.begun, self.ready) = (true, true),
                _ => {}
            }),
            Err(_) => {}
        }
    }
}

/// Says it, if a helper opened this program. False, if none did and there's nobody to tell.
pub(crate) fn say(word: Word) -> bool {
    // One that has gone since still opened it.
    tell(stdin().as_fd(), word).unwrap_or(true)
}
fn tell(to: BorrowedFd<'_>, word: Word) -> io::Result<bool> {
    let mut to = File::from(to.try_clone_to_owned()?);
    if !to.metadata()?.file_type().is_socket() {
        return Ok(false);
    }
    // Writing to a helper that has gone would otherwise end the app. Only Apple's systems have this, and only a Mac app
    // replaces itself, but all of this is checked on Linux too.
    #[cfg(target_vendor = "apple")]
    rustix::net::sockopt::set_socket_nosigpipe(&to, true)?;
    to.write_all(&[word as u8]).map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_hears_an_app_that_has_already_gone_and_an_app_outlives_its_helper() {
        let (from, to) = UnixStream::pair().unwrap();
        from.set_read_timeout(Some(PAUSE)).unwrap();
        let mut line = Line { from, begun: false, ready: false };
        line.listen();
        assert!(!line.begun && !line.ready);
        tell(to.as_fd(), Word::Begun).unwrap();
        line.listen();
        assert!(line.begun && !line.ready);
        tell(to.as_fd(), Word::Ready).unwrap();
        drop(to);
        line.listen();
        assert!(line.ready);
        let (from, to) = UnixStream::pair().unwrap();
        tell(to.as_fd(), Word::Begun).unwrap();
        // Tests ignore the signal, and a Mac app doesn't.
        #[cfg(target_vendor = "apple")]
        assert!(rustix::net::sockopt::socket_nosigpipe(&to).unwrap());
        drop(from);
        assert!(tell(to.as_fd(), Word::Ready).is_err());
        // What a person's terminal or the Finder gives an app isn't a helper, and nothing is written to it.
        let file = File::open("/dev/null").unwrap();
        assert!(!tell(file.as_fd(), Word::Ready).unwrap());
    }
}
