//! Mends files whose pages went bad. This is the only thing in Ferry that replaces a file of yours, so it happens in one
//! step, and only once every page in the new one has been proved.
use crate::{
    R,
    copy::{PART, link, room, sweep},
    disk::Bytes,
    known,
    page::{People, local},
    scan,
    shelf::{Found, Shelf, Stamp},
};
use ferry_core::{
    Print,
    archive::{self, Entry, Writer},
};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(crate) struct Mended {
    pub(crate) files: Vec<PathBuf>,
    /// Pages that came from somebody else.
    pub(crate) fetched: usize,
    /// Files that are still damaged, and why.
    pub(crate) left: Vec<(PathBuf, String)>,
    /// Notes that were damaged too. Nobody has a fingerprint for those, so they can't be mended.
    pub(crate) lost: Vec<String>,
}

pub(crate) fn repair(shelf: &Shelf, home: &Path, from: Option<&str>, keep: u64, say: &dyn Fn(&str)) -> R<Mended> {
    let given = from.map(link).transpose()?;
    let hosts = known::all(home).into_iter().filter_map(|l| Some(link(&l).ok()?.0));
    let hosts: Vec<String> = given.into_iter().map(|(host, _)| host).chain(hosts).collect();
    let mut people = People::new(hosts.iter().map(String::as_str));
    let mut out = Mended::default();
    let hurts = shelf.hurts()?;
    if !hurts.is_empty() {
        sweep(&shelf.root);
    }
    for path in hurts {
        let file = path.strip_prefix(&shelf.root).unwrap_or(&path).to_path_buf();
        match mend(shelf, &path, keep, &mut people, &mut out) {
            Ok(()) => {
                say(&format!("  {}", file.display()));
                out.files.push(file);
            }
            Err(why) => out.left.push((file, why.to_string())),
        }
    }
    Ok(out)
}

fn mend(shelf: &Shelf, path: &Path, keep: u64, people: &mut People, out: &mut Mended) -> R<()> {
    let (old, pages) = (File::open(path)?, shelf.pages(path)?);
    let about = old.metadata()?;
    if shelf.stamp(path)? != Some(Stamp::of(&about)) {
        return Err("it changed since the last check. Run `ferry check` again".into());
    }
    let dir = path.parent().ok_or("it isn't in a folder")?;
    room(dir, pages.iter().map(|p| p.bytes + 400).sum::<u64>() + about.len(), keep)?;
    let part = dir.join(format!("{PART}{}.part", std::process::id()));
    let made = write(shelf, path, &Bytes(&old, about.len()), &pages, &part, people);
    let (fetched, lost) = made.inspect_err(|_| drop(fs::remove_file(&part)))?;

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
    fs::rename(&part, path)?;
    File::open(dir)?.sync_all()?;
    scan::add(shelf, path)?;
    out.fetched += fetched;
    out.lost.extend(lost);
    Ok(())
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
            .any(&p.page(), &mut vec![])
            .map(|(b, _)| b)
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
        for e in archive::list(old).unwrap_or_default() {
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
