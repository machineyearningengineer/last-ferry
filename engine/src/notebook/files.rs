//! Files Ferry writes in a folder that isn't its own. It never changes or removes one that somebody else wrote or changed.
//!
//! Each file says which device wrote it, what it's about and a fingerprint of its name and everything in it. If that
//! doesn't fit any more, somebody moved or changed the file. It's theirs from then on, and a new one is started.
use crate::{R, disk};
use ferry_core::Print;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::Path,
};
use unicode_normalization::UnicodeNormalization;

/// Where the fingerprint goes in what's going to be written.
pub(super) const SEAL: &str = "\u{1}seal\u{1}";
const SAYS: &str = "ferry: 1 ";
/// Bigger than anything this writes.
const MOST: u64 = 64 << 20;
/// However often you change them, a folder doesn't fill with copies.
const TRIES: usize = 20;

/// A file there should be. `text` has `SEAL` in it once.
pub(super) struct Want {
    pub(super) id: String,
    /// Another device may know the same thing by another id, and it's still the same if this line is. Empty, if there's none.
    pub(super) title: String,
    pub(super) name: String,
    pub(super) text: String,
}
struct Found {
    name: String,
    device: String,
    id: String,
    title: String,
    whole: String,
}
/// What happened.
#[derive(Default)]
pub(super) struct Done {
    /// What each file is called now, in the order they were wanted.
    pub(super) names: Vec<String>,
    pub(super) written: usize,
    pub(super) removed: usize,
    /// Another device writes these.
    pub(super) theirs: usize,
}

fn sealed(name: &str, text: &str, device: &str, id: &str) -> String {
    // A disk may spell é another way than it was told to.
    let name: String = name.nfc().collect();
    let print = Print::of(format!("{name}\n{}", text.replace(SEAL, &format!("{SAYS}{device} {id}"))).as_bytes());
    text.replacen(SEAL, &format!("{SAYS}{device} {id} {print}"), 1)
}
/// A file here, if it's exactly as a Ferry wrote it.
fn read(dir: &Path, name: &str) -> Option<Found> {
    let at = dir.join(name);
    let about = fs::symlink_metadata(&at).ok()?;
    if !about.is_file() || about.len() > MOST {
        return None;
    }
    let mut file = fs::File::open(at).ok()?;
    let mut top = [0; 2048];
    let got = file.read(&mut top).ok()?;
    let told = top.get(..got)?;
    // Most files in somebody's folder aren't ours, and the rest of them is nobody's business.
    if !told.windows(SAYS.len()).any(|part| part == SAYS.as_bytes()) {
        return None;
    }
    let mut whole = told.to_vec();
    file.read_to_end(&mut whole).ok()?;
    let whole = String::from_utf8(whole).ok()?;
    // At the start of a line, or of a remark in a drawing. A title can say the same thing anywhere else.
    let starts = |at: &usize| whole.get(..*at).is_some_and(|to| to.ends_with('\n') || to.ends_with("\n<!-- "));
    let from = whole.match_indices(SAYS).map(|(at, _)| at).find(starts)?;
    let said: Vec<&str> = whole.get(from + SAYS.len()..)?.split_whitespace().take(3).collect();
    let [device, id, print] = said.as_slice() else { return None };
    let said = format!("{SAYS}{device} {id} {print}");
    let blank = format!("{}{SEAL}{}", whole.get(..from)?, whole.get(from..)?.strip_prefix(&said)?);
    let title = whole.lines().find(|line| line.starts_with("title: ")).unwrap_or_default().to_string();
    let (device, id) = (device.to_string(), id.to_string());
    let sound = sealed(name, &blank, &device, &id) == whole;
    sound.then(|| Found { name: name.into(), device, id, title, whole })
}
/// Whether only its name is on this disk.
fn elsewhere(at: &Path) -> bool {
    #[cfg(target_vendor = "apple")]
    {
        use std::os::darwin::fs::MetadataExt;
        const DATALESS: u32 = 0x4000_0000;
        fs::symlink_metadata(at).is_ok_and(|about| about.st_flags() & DATALESS != 0)
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = at;
        false
    }
}
/// Beside where it goes, so it's all there or not there at all. `new` never lands on another file.
fn put(dir: &Path, name: &str, text: &str, new: bool) -> std::io::Result<()> {
    let nonce = getrandom::u64().map_err(std::io::Error::other)?;
    let part = dir.join(format!(".ferry-{nonce:016x}.part"));
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
    let to = dir.join(name);
    let done = file.write_all(text.as_bytes()).and_then(|()| disk::sync(&file)).and_then(|()| {
        if !new {
            return fs::rename(&part, &to);
        }
        match renameat_with(CWD, &part, CWD, &to, RenameFlags::NOREPLACE) {
            // Some shared disks can't promise that, but they can still say whether there's something there.
            Err(e) if disk::unsupported(&e.into()) => match fs::symlink_metadata(&to) {
                Ok(_) => Err(ErrorKind::AlreadyExists.into()),
                Err(e) if e.kind() == ErrorKind::NotFound => fs::rename(&part, &to),
                Err(e) => Err(e),
            },
            other => other.map_err(Into::into),
        }
    });
    done.inspect_err(|_| drop(fs::remove_file(&part)))
}

/// Makes the files that end in `ending` what's wanted. `over` takes over the ones another device of yours writes.
pub(super) fn keep(dir: &Path, ending: &str, device: &str, wants: &[Want], over: bool) -> R<Done> {
    let mut names = vec![];
    for file in fs::read_dir(dir)? {
        names.extend(
            file?.file_name().into_string().ok().filter(|name| name.ends_with(ending) && !name.starts_with('.')),
        );
    }
    names.sort_unstable();
    // Opening a file that iCloud took off this disk brings it back, so somebody's other files are left where they are.
    let ours = |name: &String| wants.iter().any(|w| name.starts_with(&w.name)) || !elsewhere(&dir.join(name));
    let mut found: Vec<Found> = names.iter().filter(|name| ours(name)).filter_map(|name| read(dir, name)).collect();
    let mut done = Done::default();
    for want in wants {
        let mine = |f: &Found| f.device == device && f.id == want.id;
        // The same series, if its folder moved or another device wrote it.
        let alike = |f: &Found| {
            f.id == want.id || !want.title.is_empty() && f.title == want.title && !wants.iter().any(|w| w.id == f.id)
        };
        let at = found.iter().position(mine).or_else(|| found.iter().position(alike));
        let was = at.map(|at| found.remove(at));
        if let Some(was) = &was
            && was.device != device
            && !over
        {
            done.theirs += 1;
            done.names.push(was.name.clone());
            continue;
        }
        if let Some(was) = was {
            let text = sealed(&was.name, &want.text, device, &want.id);
            if text == was.whole {
                done.names.push(was.name);
                continue;
            }
            // It may have been changed since it was read.
            if read(dir, &was.name).is_some_and(|now| now.whole == was.whole) {
                put(dir, &was.name, &text, false)?;
                done.written += 1;
                done.names.push(was.name);
                continue;
            }
        }
        let mut free = (1..=TRIES)
            .map(|n| if n == 1 { format!("{}{ending}", want.name) } else { format!("{} {n}{ending}", want.name) });
        let name = loop {
            let name = free.next().ok_or_else(|| {
                format!("There are too many files called {} in that folder. Move some away", want.name)
            })?;
            match put(dir, &name, &sealed(&name, &want.text, device, &want.id), true) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                other => break other.map(|()| name)?,
            }
        };
        done.written += 1;
        done.names.push(name);
    }
    // You took back everything in these.
    for old in found.iter().filter(|f| f.device == device) {
        if read(dir, &old.name).is_some_and(|now| now.whole == old.whole) {
            fs::remove_file(dir.join(&old.name))?;
            done.removed += 1;
        }
    }
    Ok(done)
}
/// A name any computer can keep, from words anybody could have written.
pub(super) fn safe(title: &str) -> String {
    let odd = |c: char| c.is_control() || "/\\:*?\"<>|#^[]%".contains(c);
    let plain: String = title.nfc().map(|c| if odd(c) { ' ' } else { c }).collect();
    let mut name = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    name.truncate(name.floor_char_boundary(150));
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "Untitled".into() } else { name.into() }
}

#[cfg(test)]
mod tests;
