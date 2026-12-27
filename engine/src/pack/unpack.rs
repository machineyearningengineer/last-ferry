//! Taking everything out again, on a computer that may have a shelf of its own.
use super::{CHOSE, Packed, goes, open, print, progress, safe, small::STEP, tell, zip};
use crate::{
    R,
    action::{Answer, Asked},
    answers::{keep_free, many, now, unhex},
    copy::room,
    dress,
    scan::{self, Look},
    shelf::Fact,
    sign,
};
use aws_lc_rs::digest;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};

pub(super) fn unpack(a: &Asked) -> R<Answer> {
    let from = Path::new(a.text("from").unwrap_or(""));
    let pack = File::open(from).map_err(|e| format!("Couldn't open {}: {e}", from.display()))?;
    let (files, about) = open(&pack)?;
    if let Some(p) = files.iter().find(|p| safe(&p.path).is_none()) {
        return Err(
            format!("This pack wants to put something where it shouldn't: {}. Nothing was unpacked", p.path).into()
        );
    }
    fs::create_dir_all(a.folder)?;
    let shelf = a.shelf()?;
    let turn = crate::copy::turn(a.home, &shelf.root)?;
    turn.lock()?;
    let need = needed(&shelf.root, &files);
    room(&shelf.root, need, keep_free(a))?;
    let (private, rest): (Vec<_>, Vec<_>) = yours(&about).into_iter().partition(|f| f.what == "private");
    // Before any of it is here, or what you kept private would be shared until this got to it.
    let first = shelf.hear(&private)?;
    let (mut added, mut had, mut trouble, show) = (0, 0, vec![], progress(a, files.len()));
    for (n, p) in files.iter().enumerate() {
        show.at("Unpacking", n + 1);
        match put(&shelf.root, &pack, p) {
            Ok(true) => added += 1,
            Ok(false) => had += 1,
            Err(e) => trouble.push(format!("{}: {e}", p.path)),
        }
    }
    scan::scan(&shelf, Look::New, None)?;
    for c in about["chose"].as_array().into_iter().flatten() {
        if let (Some(name), Some(value)) = (CHOSE.iter().find(|name| c[0] == **name), c[1].as_str())
            && shelf.own(name)?.is_none()
        {
            shelf.set(name, value)?;
        }
    }
    // Signing gives every work the name that `pages` and what you've read are known by. The shelf's own name goes first.
    sign::refresh(&shelf, a.home)?;
    let heard = first + shelf.hear(&rest)?;
    dress::take(a.home, &about["look"])?;
    let mut text = format!(
        "Unpacked {} into {}{}",
        many(added, "file"),
        shelf.root.display(),
        if heard > 0 { ", with what you've read and marked" } else { "" }
    );
    if had > 0 {
        text += &format!("\n{} already here", many(had, "file") + if had == 1 { " was" } else { " were" });
    }
    Ok(tell(json!({ "files": added, "had": had, "heard": heard, "trouble": trouble }), text, &trouble))
}
/// Only what's about comics, and never from the future. Two clocks never quite agree, so a day is allowed. Otherwise a pack could add a device, or outlast anything you do.
pub(super) fn yours(about: &Value) -> Vec<Fact> {
    let latest = i64::try_from(now() + 24 * 60 * 60).unwrap_or(0).saturating_mul(1000);
    let read = |v: &Value| {
        let (about, what) = (unhex(v[0].as_str()?)?, v[1].as_str().filter(|what| goes(what))?.to_string());
        let (spot, value) = (v[2].as_i64()?, v[3].as_str()?.to_string());
        // Unreading and removing a bookmark are local choices, never additions from a pack.
        if value.is_empty() && matches!(what.as_str(), "place" | "done" | "mark") {
            return None;
        }
        // Somebody else's pack can't share what you keep private, or say which choice your folders go by.
        let choice = about == b"private";
        let fits = what != "private" || (spot > 0 && !value.is_empty() && (!choice || value == "1"));
        fits.then_some(Fact { about, what, spot, value, at: v[4].as_i64()?.min(latest) })
    };
    about["yours"].as_array().into_iter().flatten().filter_map(read).collect()
}
/// Adds one file, and says whether it wasn't here. A different one with the same name stays, and this goes beside it.
fn put(root: &Path, pack: &File, p: &Packed) -> R<bool> {
    let mut ready = None;
    choose(root, p, |to| {
        let stage = match &mut ready {
            Some(stage) => stage,
            None => {
                let dir = to.parent().ok_or("it has a strange name")?;
                fs::create_dir_all(dir)?;
                if !dir.canonicalize()?.starts_with(root) {
                    return Err("its folder is a link to somewhere else".into());
                }
                let mut stage = super::staging::Stage::new(dir)?;
                p.out(pack, &mut |b| Ok(stage.file.write_all(b)?))?;
                stage.file.sync_all()?;
                ready.insert(stage)
            }
        };
        match stage.publish(to) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e.into()),
        }
    })
}

/// Check the same names and bytes for the space estimate and the real write.
/// If another writer took a free name, check what it put there before trying the next.
fn choose(root: &Path, p: &Packed, mut add: impl FnMut(&Path) -> R<bool>) -> R<bool> {
    let at = root.join(safe(&p.path).ok_or("it has a strange name")?);
    let dir = at.parent().ok_or("it has a strange name")?;
    for ancestor in dir.ancestors() {
        match ancestor.canonicalize() {
            Ok(path) if path.starts_with(root) => break,
            Ok(_) => return Err("its folder is a link to somewhere else".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let (stem, end) = (at.file_stem().unwrap_or_default(), at.extension().unwrap_or_default());
    let beside = (2..100).map(|n| dir.join(format!("{} ({n}).{}", stem.to_string_lossy(), end.to_string_lossy())));
    for to in std::iter::once(at.clone()).chain(beside) {
        match fs::symlink_metadata(&to) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if add(&to)? {
                    return Ok(true);
                }
            }
            Err(e) => return Err(e.into()),
        }
        if is(&to, p)? {
            return Ok(false);
        }
    }
    Err("there are too many others with its name".into())
}
/// Whether this file already has those bytes.
fn is(at: &Path, p: &Packed) -> R<bool> {
    let meta = fs::symlink_metadata(at)?;
    if !meta.is_file() || meta.len() != p.bytes {
        return Ok(false);
    }
    let (file, mut sum) = (File::open(at)?, digest::Context::new(&digest::SHA256));
    for start in (0..p.bytes).step_by(STEP as usize) {
        sum.update(&zip::read(&file, start, STEP.min(p.bytes - start)).ok_or("it's being changed")?);
    }
    Ok(print(sum)? == p.print)
}

pub(super) fn needed(root: &Path, files: &[Packed]) -> u64 {
    let mut need = 0u64;
    for p in files {
        // If we cannot check a name, reserve the bytes. Extraction reports errors per file.
        if choose(root, p, |_| Ok(true)).unwrap_or(true) {
            need = need.saturating_add(p.bytes);
        }
    }
    need
}
