//! Which device this is, among yours. It isn't your key. A key is your name, and moving to a new phone brings it along, so
//! for a while two devices can have the same one.
use crate::{
    R,
    disk::{self, free_name},
};
use std::{
    fs,
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

/// This device's own number. The file also says which spot on the disk it's in. A copy is always in another spot, so a
/// device that was copied knows it, and takes a new number. A move keeps it.
pub(crate) fn device(home: &Path) -> R<String> {
    let at = home.join("device");
    let read = || {
        let text = fs::read_to_string(&at).ok()?;
        let (id, spot) = text.trim().split_once(' ')?;
        (spot.parse() == Ok(fs::metadata(&at).ok()?.ino())).then(|| id.to_string())
    };
    if let Some(id) = read() {
        return Ok(id);
    }
    disk::make(home)?;
    // Two programs may have started at once. The second takes the number the first made.
    let _turn = disk::turn(home, "device")?;
    if let Some(id) = read() {
        return Ok(id);
    }
    let mut new = [0; 16];
    getrandom::fill(&mut new).map_err(|_| "couldn't make a number for this device")?;
    let id: String = new.iter().map(|b| format!("{b:02x}")).collect();
    let part = free_name(home, "device-part");
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part)?;
    write!(f, "{id} {}", f.metadata()?.ino())?;
    f.sync_all()?;
    fs::rename(&part, &at)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_another_device_and_a_move_is_not() {
        let home = std::env::temp_dir().join(format!("ferry-whoami-{}", std::process::id()));
        let (one, two, moved) = (home.join("one"), home.join("two"), home.join("moved"));
        let id = device(&one).unwrap();
        assert_eq!(device(&one).unwrap(), id);
        fs::create_dir_all(&two).unwrap();
        fs::copy(one.join("device"), two.join("device")).unwrap();
        let other = device(&two).unwrap();
        assert!(other != id && device(&two).unwrap() == other, "a copy takes a new number once");
        fs::rename(&one, &moved).unwrap();
        assert_eq!(device(&moved).unwrap(), id);
        fs::remove_dir_all(home).unwrap();
    }
}
