//! Somebody's shelf, as they last signed it. Its lists are kept, so if nothing changed that's one small question, and if a
//! little changed, only that is sent.
use crate::{
    R,
    copy::weight,
    line::{Line, Stop},
};
use ferry_core::{
    Fault, Print, PublicKey,
    format::{Item, Latest, Library, Release},
    http::Thing,
    list::{self, List},
    name,
    verdict::follows,
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// How often to begin again if they publish while we're reading. What came the last time is already here.
const TRIES: usize = 4;

/// The lists somebody's shelf is made of, in a folder of their own.
struct Kept {
    dir: PathBuf,
    used: HashSet<String>,
}
impl Kept {
    fn get(&mut self, line: &mut Line, print: Print, most: u64) -> R<Vec<u8>> {
        let (name, right) = (print.to_string(), |raw: &Vec<u8>| Print::of(raw) == print);
        let at = self.dir.join(&name);
        let raw = match fs::read(&at).ok().filter(right) {
            Some(raw) => raw,
            None => {
                let raw = Some(line.get(Thing::File(print), most)?).filter(right).ok_or(Fault::Changed)?;
                // Only to save time later, so it doesn't matter if it can't be kept.
                let part = self.dir.join(format!("{name}.{}", std::process::id()));
                let _ = fs::create_dir_all(&self.dir)
                    .and_then(|()| fs::write(&part, &raw))
                    .and_then(|()| fs::rename(&part, &at));
                raw
            }
        };
        self.used.insert(name);
        Ok(raw)
    }
    /// Lets go of what isn't in it any more.
    fn tidy(&self) {
        for e in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if !self.used.contains(e.file_name().to_string_lossy().as_ref()) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

pub(crate) fn kept(home: &Path, by: PublicKey) -> PathBuf {
    home.join("shelves").join(by.to_string())
}
/// Whether any of these was on their shelf when they last showed it to us. Asking them for anything else would tell them
/// what you read.
pub(crate) fn listed(home: &Path, by: PublicKey, releases: &[Print]) -> bool {
    let names: Vec<String> = releases.iter().map(Print::to_string).collect();
    let mut files = fs::read_dir(kept(home, by)).into_iter().flatten().flatten();
    // Somebody can share one release with no shelf around it. Then the file is the release itself.
    files.any(|e| {
        if e.file_name() == "latest" {
            return false;
        }
        let list = if names.is_empty() { String::new() } else { fs::read_to_string(e.path()).unwrap_or_default() };
        names.iter().any(|name| e.file_name() == name.as_str() || list.contains(name))
    })
}

/// A chapter left out because it can't be read, and why.
pub(crate) struct Odd {
    pub(crate) title: String,
    pub(crate) why: String,
}
/// One chapter's list, checked. If only this chapter is wrong, the rest of their shelf can still come. If they've gone, or
/// this computer can't go on, that's an error.
pub(crate) fn chapter(line: &mut Line, item: &Item) -> R<Result<(Vec<u8>, Release), Odd>> {
    let got = line.get(Thing::File(item.release), Release::MOST).and_then(|raw| {
        if Print::of(&raw) != item.release {
            return Err(Fault::Changed.into());
        }
        let list = list::open(&raw, item.from)?;
        // It's kept as one file, and a CBZ can't be longer than this.
        if weight(&raw, &list) > u32::MAX.into() { Err(Fault::TooLong.into()) } else { Ok((raw, list)) }
    });
    match got {
        Err(e) if line.answers() && (e.is::<Fault>() || matches!(e.downcast_ref(), Some(Stop::Missing))) => {
            let title = item.title.as_deref().map(name::clean).filter(|t| !t.is_empty());
            Ok(Err(Odd { title: title.unwrap_or_else(|| "A chapter with no name".into()), why: e.to_string() }))
        }
        got => got.map(Ok),
    }
}

/// The newest thing this key has signed, a whole shelf or one release: what it's called, and what's on it.
pub(crate) fn newest(
    line: &mut Line,
    home: &Path,
    key: PublicKey,
    seen: Option<&(u8, Latest)>,
) -> R<((u8, Latest), String, Vec<Item>)> {
    let mut tries = 0..TRIES;
    loop {
        let notice = line.get(Thing::Newest(key), Latest::MOST)?;
        let signed: (u8, Latest) = list::open_with(&notice, key)?;
        follows(seen, &signed)?;
        crate::catalogue::check_pin(home, key, &signed)?;
        let mut kept = Kept { dir: kept(home, key), used: HashSet::new() };
        match whole(key, signed.1.list, |print, most| kept.get(line, print, most)) {
            // It was published again after we asked, so the answer points at something that's gone.
            Err(e) if tries.next().is_some() && matches!(e.downcast_ref(), Some(Stop::Missing)) => {}
            got => {
                let (name, items) = got?;
                // A reader can carry the original signed notice even when the publisher goes away.
                // Cache writes are optional. An incomplete cache cannot pass catalogue verification.
                kept.used.insert("latest".into());
                kept.tidy();
                let _ = crate::disk::secret(&kept.dir.join("latest"), &notice);
                return Ok((signed, name, items));
            }
        }
    }
}
pub(crate) fn whole(
    key: PublicKey,
    print: Print,
    mut get: impl FnMut(Print, u64) -> R<Vec<u8>>,
) -> R<(String, Vec<Item>)> {
    let raw = get(print, Library::MOST)?;
    let theirs = match list::open::<Library>(&raw, key) {
        Err(Fault::BadList) => {
            let Release { title, .. } = list::open(&raw, key)?;
            let title = Some(title);
            let one = Item { from: key, release: print, title, series: None, label: None, date: None, docks: None };
            return Ok((one.title.clone().unwrap_or_default(), vec![one]));
        }
        theirs => theirs?,
    };
    let (mut items, mut left) = (theirs.items, list::WHOLE.saturating_sub(raw.len() as u64));
    for part in theirs.parts.unwrap_or_default() {
        let raw = get(part, list::PART.min(left))?;
        left = left.checked_sub(raw.len() as u64).ok_or(Fault::TooBig)?;
        items.extend(list::part(&raw, part)?);
    }
    Ok((theirs.name, items))
}
