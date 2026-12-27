//! Publish private files only after their bytes have reached the disk.
use super::{File, OpenOptionsExt, Path, R, Write, fs};
use std::io;

pub(super) fn replace(at: &Path, what: &[u8], mut sync: impl FnMut(&File) -> io::Result<()>) -> R<()> {
    let dir = at.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = File::open(dir)?;
    let nonce = getrandom::u64().map_err(|_| "Couldn't make a temporary file name")?;
    let part = dir.join(format!(".secret-{nonce:016x}.part"));
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part)?;
    let publish = f.write_all(what).and_then(|()| sync(&f)).and_then(|()| fs::rename(&part, at));
    publish.inspect_err(|_| drop(fs::remove_file(&part)))?;
    sync(&folder)?;
    Ok(())
}

/// On Apple, sync_all requests F_FULLFSYNC. Some shared disks only support fsync.
pub(crate) fn sync(file: &File) -> io::Result<()> {
    let result = file.sync_all();
    #[cfg(target_vendor = "apple")]
    let result = fallback(result, || rustix::fs::fsync(file).map_err(Into::into));
    result
}

#[cfg(any(target_vendor = "apple", test))]
fn fallback(result: io::Result<()>, plain: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if unsupported(&e) => plain(),
        other => other,
    }
}

pub(crate) fn unsupported(e: &io::Error) -> bool {
    use rustix::io::Errno;
    let never = [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOSYS, Errno::NOTTY];
    Errno::from_io_error(e).is_some_and(|e| never.contains(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::tests::Home;
    use rustix::io::Errno;

    #[test]
    fn secret_syncs_the_directory_after_rename_and_reports_failure() -> R<()> {
        let home = Home::new("secret-durability");
        let at = home.0.join("private");
        fs::write(&at, b"old")?;
        let mut steps = Vec::new();
        let result = replace(&at, b"new", |file| {
            let directory = file.metadata()?.is_dir();
            steps.push((directory, fs::read(&at)?));
            if directory { Err(Errno::IO.into()) } else { file.sync_all() }
        });
        assert_eq!(steps, [(false, b"old".to_vec()), (true, b"new".to_vec())]);
        assert!(result.is_err());
        assert_eq!(fs::read(&at)?, b"new");
        Ok(())
    }

    #[test]
    fn a_failed_secret_write_leaves_the_previous_copy_and_unrelated_files() -> R<()> {
        let home = Home::new("secret-write");
        let at = home.0.join("private");
        let part = at.with_added_extension("part");
        fs::write(&at, b"old")?;
        fs::write(&part, b"someone else's")?;
        assert!(replace(&at, b"new", |_| Err(Errno::IO.into())).is_err());
        assert_eq!(fs::read(&at)?, b"old");
        assert_eq!(fs::read(&part)?, b"someone else's");
        assert_eq!(fs::read_dir(&home.0)?.count(), 3);
        Ok(())
    }

    #[test]
    fn only_an_unsupported_full_sync_gets_a_second_attempt() {
        let bad = || Err(io::Error::from(Errno::IO));
        assert!(fallback(Ok(()), bad).is_ok());
        for error in [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOTTY, Errno::NOSYS] {
            assert!(fallback(Err(error.into()), || Ok(())).is_ok());
            let result = fallback(Err(error.into()), bad);
            assert_eq!(result.err().as_ref().and_then(Errno::from_io_error), Some(Errno::IO));
        }
        for error in [Errno::IO, Errno::NOSPC, Errno::NODEV, Errno::ACCESS] {
            let result = fallback(Err(error.into()), || Ok(()));
            assert_eq!(result.err().as_ref().and_then(Errno::from_io_error), Some(error));
        }
    }
}
