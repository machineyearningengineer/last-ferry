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
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};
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
/// How much of a file's name goes into the one beside it, in bytes: all of it, or less if the disk says that's too long.
/// Most stop at 255, and some encrypted folders at 143.
const LONGEST: [usize; 3] = [usize::MAX, 240, 130];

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
    let mut people = People::new(known::askable(home, given)?);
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
    let old = File::open(path).map_err(|e| match waiting(path) {
        Some(new) if e.kind() == ErrorKind::NotFound => {
            let new = new.file_name().unwrap_or_default().to_string_lossy();
            format!("It's missing, and {new} beside it may be the mended one. If it is, give it the old name")
        }
        _ => e.to_string(),
    })?;
    let pages = shelf.pages(path)?;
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
        let done = replace(&part, path, &about, |new, path| fs::rename(new, path));
        if let Some((new, e)) = done.inspect_err(|_| drop(fs::remove_file(&part)))? {
            out.unsure.push(short(path));
            let (new, name) = (short(&new), path.file_name().unwrap_or_default().to_string_lossy());
            return Err(format!(
                "The disk failed: {e}. If {name} is gone, give its name to {}. If both are there, compare them before \
                 you delete either",
                new.display()
            )
            .into());
        }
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
    let read = sync(dir).map_err(Into::into).and_then(|()| scan::add(shelf, path));
    read.map(drop).inspect_err(|_| out.unread.push(short(path)))
}

/// A name beside a file, such as `One.cbz.new`. Ferry doesn't open or sweep away a name like that.
fn named(path: &Path, ending: &str, longest: usize) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    if name.len() > longest {
        let mut short = name.to_string_lossy().into_owned();
        short.truncate(short.floor_char_boundary(longest));
        name = short.into();
    }
    path.with_file_name(name).with_added_extension(ending)
}
/// Takes a name like that, if nobody has it. `take` fails if somebody does, so an older file is never written over.
fn beside(path: &Path, ending: &str, take: impl Fn(&Path) -> io::Result<()>) -> R<PathBuf> {
    let (mut n, mut cut) = (1, 0);
    loop {
        let first = named(path, ending, LONGEST[cut]);
        let to = if n == 1 { first } else { numbered(&first, n) };
        match take(&to) {
            Ok(()) => return Ok(to),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) if e.kind() == ErrorKind::InvalidFilename && cut + 1 < LONGEST.len() => cut += 1,
            Err(e) => return Err(e.into()),
        }
    }
}
fn take(to: &Path) -> io::Result<()> {
    File::create_new(to).map(drop)
}
/// The mended file, if a mend stopped before it got its name.
fn waiting(path: &Path) -> Option<PathBuf> {
    LONGEST.iter().map(|&most| named(path, "new", most)).find(|new| fs::metadata(new).is_ok_and(|m| m.len() > 0))
}
/// Makes the names in a folder survive a power cut, on a disk that can do that.
fn sync(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all().or_else(|e| if never_syncs(&e) { Ok(()) } else { Err(e) })
}
/// Whether a disk can't sync a folder at all. One that can and fails is something else.
fn never_syncs(e: &io::Error) -> bool {
    let never = [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOSYS, Errno::NOTTY];
    Errno::from_io_error(e).is_some_and(|e| never.contains(&e))
}

/// Puts the new file in place of the old one, when it has everything the old one had. Some disks do that in two steps,
/// and one that fails in between leaves only the new file. So by then it has a name that's never swept away. If the old
/// file may be gone, this says where the new one is and what went wrong.
fn replace(
    part: &Path,
    path: &Path,
    about: &Metadata,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> R<Option<(PathBuf, io::Error)>> {
    let new = beside(path, "new", take)?;
    let ready = || -> R<()> {
        fs::rename(part, &new)?;
        sync(path.parent().ok_or("it isn't in a folder")?)?;
        if stays(path, about) { Ok(()) } else { Err("it changed while it was being mended".into()) }
    };
    ready().inspect_err(|_| drop(fs::remove_file(&new)))?;
    match rename(&new, path) {
        Ok(()) => Ok(None),
        Err(e) if stays(path, about) => {
            let _ = fs::remove_file(&new);
            Err(e.into())
        }
        // The old one is gone, so there's nothing to replace any more.
        Err(_) if matches!(fs::exists(path), Ok(false)) && rename(&new, path).is_ok() => Ok(None),
        Err(e) => Ok(Some((new, e))),
    }
}

/// Puts the new file in place of the old one, and keeps the old one beside it as `One.cbz.old`. Ferry doesn't open or
/// sweep away a name like that. Says where it is, and what went wrong if the disk failed halfway. Then it could be that
/// the old file has no other name left, so nobody may delete that one.
fn swap(part: &Path, path: &Path, old: &File, about: &Metadata) -> R<(PathBuf, io::Result<()>)> {
    let kept = beside(path, "old", take)?;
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

    /// A shelf with an old file and a finished new one, and what the old one is like.
    fn halfway(name: &str) -> (PathBuf, PathBuf, PathBuf, Metadata) {
        let base = std::env::temp_dir().join(format!("ferry-replace-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let (one, part) = (base.join("One.cbz"), base.join(format!("{PART}1-0.part")));
        fs::write(&one, b"old").unwrap();
        fs::write(&part, b"mended").unwrap();
        let about = fs::metadata(&one).unwrap();
        (base, one, part, about)
    }
    fn names(base: &Path) -> Vec<String> {
        let mut all: Vec<_> =
            fs::read_dir(base).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }
    fn failed() -> io::Result<()> {
        Err(io::Error::other("the drive is gone"))
    }

    #[test]
    fn a_rename_that_stops_halfway_never_costs_the_comic() {
        let (base, one, part, about) = halfway("gone");
        let gone = replace(&part, &one, &about, |_, to| {
            let _ = fs::remove_file(to);
            failed()
        });
        sweep(&base);
        assert_eq!(names(&base), ["One.cbz.new"], "a sweep leaves the only copy");
        assert_eq!(fs::read(base.join("One.cbz.new")).unwrap(), b"mended");
        assert_eq!(gone.unwrap().unwrap().0, base.join("One.cbz.new"), "and it says where that is");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_comic_that_went_missing_is_put_back_if_the_disk_works_again() {
        let (base, one, part, about) = halfway("back");
        let first = std::cell::Cell::new(true);
        let done = replace(&part, &one, &about, |new, to| {
            if first.take() {
                fs::remove_file(to)?;
                return failed();
            }
            fs::rename(new, to)
        });
        assert!(done.unwrap().is_none());
        assert_eq!((names(&base), fs::read(&one).unwrap()), (vec!["One.cbz".to_string()], b"mended".to_vec()));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_rename_that_did_nothing_leaves_nothing_behind() {
        let (base, one, part, about) = halfway("same");
        fs::write(base.join("One.cbz.new"), b"yours").unwrap();
        assert!(replace(&part, &one, &about, |_, _| failed()).is_err());
        assert_eq!(names(&base), ["One.cbz", "One.cbz.new"]);
        assert_eq!(fs::read(&one).unwrap(), b"old");
        assert_eq!(fs::read(base.join("One.cbz.new")).unwrap(), b"yours", "a file with that name isn't written over");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_rename_that_worked_but_says_it_failed_keeps_the_new_file() {
        let (base, one, part, about) = halfway("done");
        let done = replace(&part, &one, &about, |new, to| fs::rename(new, to).and_then(|()| failed()));
        assert!(done.unwrap().is_some(), "nobody can be sure");
        assert_eq!((names(&base), fs::read(&one).unwrap()), (vec!["One.cbz".to_string()], b"mended".to_vec()));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_long_name_still_has_room_beside_it() {
        let one = PathBuf::from(format!("/shelf/{}.cbz", "é".repeat(68)));
        for most in [255, 143] {
            let fits = |to: &Path| match to.file_name().unwrap().len() {
                n if n > most => Err(ErrorKind::InvalidFilename.into()),
                _ if to == named(&one, "new", 130) => Err(ErrorKind::AlreadyExists.into()),
                _ => Ok(()),
            };
            let new = beside(&one, "new", fits).unwrap();
            assert!(new.extension().unwrap() == "new" && new.file_name().unwrap().len() <= most);
            assert_eq!(new == named(&one, "new", usize::MAX), most == 255, "it's only cut if it has to be");
        }
    }

    #[test]
    fn only_a_disk_that_never_syncs_folders_is_let_off() {
        assert!([Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL].iter().all(|&e| never_syncs(&e.into())));
        assert!([Errno::IO, Errno::NOSPC, Errno::NODEV].iter().all(|&e| !never_syncs(&e.into())));
    }
}
