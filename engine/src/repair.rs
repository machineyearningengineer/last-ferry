//! Mends files whose pages went bad. This is the only thing in Ferry that replaces a file of yours, so it happens in one
//! step, and only once every page in the new one has been proved.
use crate::{
    R,
    copy::{PART, busy, link, room, sweep, turn},
    disk::Bytes,
    known,
    page::{People, local},
    scan,
    shelf::{Found, Shelf, Stamp, numbered},
    theirs,
};
use ferry_core::{
    Print,
    archive::{self, Entry, Writer},
};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs::{self, File, Metadata},
    io::{self, BufWriter, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

/// What to do with a note that's too damaged to keep.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Care {
    /// Somebody asked, and they're told what was left out.
    Tell,
    /// Nobody's watching, so the file stays as it is.
    LoseNothing,
}
/// So two at once never write to the same place.
static PARTS: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
pub(crate) struct Mended {
    pub(crate) files: Vec<PathBuf>,
    /// Pages that came from somebody else.
    pub(crate) fetched: usize,
    /// Files that are still damaged, and why.
    pub(crate) left: Vec<(PathBuf, String)>,
    /// Notes that were damaged too. Nobody has a fingerprint for those, so they can't be mended.
    pub(crate) lost: Vec<String>,
    /// Old files that had something the new ones don't, and where they are now.
    pub(crate) kept: Vec<PathBuf>,
    /// Files in `left` that were replaced all the same, and couldn't be read after that.
    pub(crate) unread: Vec<PathBuf>,
    /// Files in `left` that may have been replaced. The disk said it failed, and that isn't always so.
    pub(crate) unsure: Vec<PathBuf>,
}

pub(crate) fn repair(
    shelf: &Shelf,
    home: &Path,
    from: Option<&str>,
    keep: u64,
    care: Care,
    say: &dyn Fn(&str),
) -> R<Mended> {
    let given = from.map(link).transpose()?;
    let by = given.as_ref().map(|place| place.by);
    let mut people = People::new(known::askable(home, given));
    let mut out = Mended::default();
    let hurts = shelf.hurts()?;
    let turn = turn(home, &shelf.root)?;
    if !hurts.is_empty() && !busy(&turn) {
        sweep(&shelf.root);
    }
    for path in hurts {
        let file = path.strip_prefix(&shelf.root).unwrap_or(&path).to_path_buf();
        // Whoever you named, and whoever had it on their shelf. Nobody else hears what you have.
        let releases = shelf.releases_in(&path)?;
        people.only(|who| by == Some(who) || theirs::listed(home, who, &releases));
        match mend(shelf, &path, keep, care, &mut people, &mut out) {
            Ok(()) => {
                shelf.tell("page.mended", &serde_json::json!({ "file": file.to_string_lossy() }))?;
                say(&format!("  {}", file.display()));
                out.files.push(file);
            }
            Err(why) => out.left.push((file, why.to_string())),
        }
    }
    Ok(out)
}

fn mend(shelf: &Shelf, path: &Path, keep: u64, care: Care, people: &mut People, out: &mut Mended) -> R<()> {
    let (old, pages) = (File::open(path)?, shelf.pages(path)?);
    let about = old.metadata()?;
    if shelf.stamp(path)? != Some(Stamp::of(&about)) {
        return Err("it changed since the last check. Run `ferry check` again".into());
    }
    if pages.is_empty() {
        // With nothing to compare a new file with, an empty one would look right. So it's only read, like a new comic.
        let why = "Ferry doesn't know any of its pages, so there's nothing to mend it with";
        return Err(match scan::add(shelf, path) {
            Ok(_) => format!("{why}. It was read again just now"),
            Err(e) => format!("{why}, and it still can't be read: {e}. Run `ferry repair` again later"),
        }
        .into());
    }
    let dir = path.parent().ok_or("it isn't in a folder")?;
    room(dir, pages.iter().map(|p| p.bytes + 400).sum::<u64>() + about.len(), keep)?;
    let part = dir.join(format!("{PART}{}-{}.part", std::process::id(), PARTS.fetch_add(1, Relaxed)));
    let made = write(shelf, path, &Bytes(&old, about.len()), &pages, &part, people);
    let (fetched, lost) = made.inspect_err(|_| drop(fs::remove_file(&part)))?;
    if care == Care::LoseNothing && !lost.is_empty() {
        fs::remove_file(&part)?;
        return Err("something beside its pages is damaged too, and `ferry repair` would leave that out".into());
    }

    // Read back from the disk, so what's proved is the file itself.
    let new = File::open(&part)?;
    let prints = |all: &[Found]| all.iter().map(|p| p.print).collect::<Vec<_>>();
    let same = scan::open(path, &new, new.metadata()?.len()).is_ok_and(|o| prints(&o.pages) == prints(&pages));
    // Somebody may have saved over it while we were busy. Theirs wins.
    if !same || Stamp::of(&fs::metadata(path)?) != Stamp::of(&about) {
        fs::remove_file(&part)?;
        return Err(
            if same { "it changed while it was being mended" } else { "the disk didn't keep what was saved" }.into()
        );
    }
    fs::set_permissions(&part, about.permissions())?;
    let short = |p: &Path| p.strip_prefix(&shelf.root).unwrap_or(p).to_path_buf();
    if lost.is_empty() {
        fs::rename(&part, path)?;
    } else {
        let done = swap(&part, path, &old, &about);
        if !matches!(done, Ok((_, Ok(())))) {
            let _ = fs::remove_file(&part);
        }
        let (kept, sure) = done.map_err(|e| format!("the old file couldn't be kept beside a new one: {e}"))?;
        if let Err(e) = sure {
            out.unsure.push(short(path));
            let kept = short(&kept);
            return Err(
                format!("The disk failed: {e}. Compare it with {} before you delete either", kept.display()).into()
            );
        }
        out.kept.push(short(&kept));
    }
    // It's done from here on, whatever happens next.
    out.fetched += fetched;
    out.lost.extend(lost);
    let read = File::open(dir).and_then(|dir| dir.sync_all()).map_err(Into::into).and_then(|()| scan::add(shelf, path));
    read.map(drop).inspect_err(|_| out.unread.push(short(path)))
}

/// Puts the new file in place of the old one, and keeps the old one beside it as `One.cbz.old`. Ferry doesn't open or
/// sweep away a name like that. Says where it is, and what went wrong if the disk failed halfway. Then it could be that
/// the old file has no other name left, so nobody may delete that one.
fn swap(part: &Path, path: &Path, old: &File, about: &Metadata) -> R<(PathBuf, io::Result<()>)> {
    let first = path.with_added_extension("old");
    let mut n = 1;
    let kept = loop {
        let to = if n == 1 { first.clone() } else { numbered(&first, n) };
        // This takes the name only if nobody has it, so an older one is never written over.
        match File::create_new(&to) {
            Ok(_) => break to,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let tidy = |_: &io::Error| drop(fs::remove_file(&kept));
    fs::rename(part, &kept).inspect_err(tidy)?;
    // The two change names in one step. The old one isn't read, so a bad spot in it doesn't matter.
    match renameat_with(CWD, &kept, CWD, path, RenameFlags::EXCHANGE) {
        Ok(()) => return Ok((kept, Ok(()))),
        Err(e) if !stays(path, about) => return Ok((kept, Err(e.into()))),
        Err(_) => {}
    }
    // Some USB sticks can't do that, so there it's copied first.
    fs::rename(&kept, part).inspect_err(tidy)?;
    let mut to = File::create_new(&kept)?;
    let mut copy = || -> R<()> {
        io::copy(&mut &*old, &mut to)?;
        to.sync_all()?;
        fs::set_permissions(&kept, about.permissions())?;
        File::open(path.parent().ok_or("it isn't in a folder")?)?.sync_all()?;
        if Stamp::of(&fs::metadata(path)?) != Stamp::of(about) {
            return Err("it changed while it was being mended".into());
        }
        Ok(())
    };
    copy().inspect_err(|_| drop(fs::remove_file(&kept)))?;
    match fs::rename(part, path) {
        Err(e) if stays(path, about) => {
            let _ = fs::remove_file(&kept);
            Err(e.into())
        }
        done => Ok((kept, done)),
    }
}

/// Whether the old file is surely still there. If it can't be looked at, it isn't sure.
fn stays(path: &Path, about: &Metadata) -> bool {
    fs::metadata(path).is_ok_and(|now| Stamp::of(&now) == Stamp::of(about))
}

/// Writes the whole file again with every page right. Says how many pages came from somebody else, and which notes were
/// too damaged to keep.
fn write(
    shelf: &Shelf,
    path: &Path,
    old: &Bytes,
    pages: &[Found],
    part: &Path,
    people: &mut People,
) -> R<(usize, Vec<String>)> {
    let (mut out, mut fetched, mut lost) = (BufWriter::with_capacity(1 << 20, File::create(part)?), 0, vec![]);
    let mut good = |p: &Found| -> R<Vec<u8>> {
        // Read from where the page was, so it's found even if the list at the end of the CBZ is what broke.
        let entry = Entry {
            name: String::new(),
            start: p.start,
            packed: p.packed,
            size: p.bytes,
            squeezed: p.squeezed,
            crc: 0,
        };
        let here = entry.bytes(old).ok().filter(|b| Print::of(b) == p.print).or_else(|| local(shelf, &p.print));
        if let Some(b) = here {
            return Ok(b);
        }
        fetched += 1;
        people
            .any(&p.page())
            .map_err(|e| format!("{}: {e}", if p.name.is_empty() { "the picture" } else { &p.name }).into())
    };
    if scan::archive(path) {
        let mut writer = Writer::default();
        let mut add = |name: &str, data: &[u8]| -> R<()> {
            out.write_all(&writer.add(name, data)?)?;
            Ok(out.write_all(data)?)
        };
        for p in pages {
            add(&p.name, &good(p)?)?;
        }
        let seal = shelf.seal_in(path)?;
        if let Some(raw) = &seal {
            add(archive::SEAL, raw)?;
        }
        let inside = archive::list(old).unwrap_or_else(|_| {
            // It can't be read, and that doesn't mean there was nothing.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            lost.push(format!("Anything beside the pages in {name}"));
            vec![]
        });
        for e in inside {
            if pages.iter().any(|p| p.name == e.name) || (e.name == archive::SEAL && seal.is_some()) {
                continue;
            }
            match e.bytes(old).ok().filter(|b| e.intact(b)) {
                Some(b) => add(&e.name, &b)?,
                None => lost.push(e.name),
            }
        }
        out.write_all(&writer.finish()?)?;
    } else {
        out.write_all(&good(pages.first().ok_or("there's no page to mend")?)?)?;
    }
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok((fetched, lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_file_only_counts_as_there_if_it_can_be_seen() {
        let base = std::env::temp_dir().join(format!("ferry-stays-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let (one, new) = (base.join("One.cbz"), base.join("new"));
        fs::write(&one, b"old").unwrap();
        let about = fs::metadata(&one).unwrap();
        assert!(stays(&one, &about));
        fs::write(&new, b"new").unwrap();
        fs::rename(&new, &one).unwrap();
        assert!(!stays(&one, &about), "it was replaced");
        fs::remove_file(&one).unwrap();
        assert!(!stays(&one, &about), "it's gone");
        std::os::unix::fs::symlink(&one, &one).unwrap();
        assert!(!stays(&one, &about), "it can't be looked at");
        fs::remove_dir_all(&base).unwrap();
    }
}
