//! Signs the shelf, so anybody who copies it can check it.
use crate::{
    R, coming, disk, parts,
    shelf::{Shelf, same},
};
use ferry_core::{
    Print, SecretKey,
    format::{Item, Latest, Library, Release},
    list,
    verdict::next_number,
};
use std::{path::Path, time::SystemTime};

/// Signs it again as whoever you are here, under the name it has.
pub(crate) fn refresh(shelf: &Shelf, home: &Path) -> R<()> {
    publish(shelf, &disk::key(home)?, &shelf.own("name")?.unwrap_or("My shelf".into()))
}
/// Signs what's new, and one shelf that points at everything. A publisher's own seal is passed on untouched. If nothing
/// changed since last time, this does nothing.
pub(crate) fn publish(shelf: &Shelf, key: &SecretKey, name: &str) -> R<()> {
    let by = key.public();
    shelf.begin()?;
    loop {
        let some = shelf.unsigned(100)?;
        if some.is_empty() {
            break;
        }
        for w in some {
            let found = shelf.pages_of(w.id)?;
            let files = found.iter().map(|f| f.page()).collect();
            let release = Release { by, title: w.title, number: 1, docks: vec![], files, about: shelf.told_by(w.id)? };
            // Only a folder of over 5,000 loose pictures is refused. It stays on your shelf, but isn't shared.
            shelf.sign(w.id, &found, by, list::seal(&release, key).ok().as_deref())?;
            // You had these pages all along, or just added them, so there's nothing left to fetch.
            for listed in shelf.asleep_like(&same(found.iter().map(|f| f.print)))? {
                coming::find(&shelf.root, &listed).map(|note| coming::drop(shelf, &note)).transpose()?;
            }
        }
    }
    let own =
        |field, value| Ok::<_, Box<dyn std::error::Error + Send + Sync>>(shelf.own(field)?.as_deref() == Some(value));
    // A new key signs everything again, so people hear that the old one was replaced.
    let signer = format!("{by} {}", key.lock());
    if !own("signer", &signer)? || !own("changed", "0")? || !own("name", name)? || shelf.own("newest")?.is_none() {
        let last = shelf.own("number")?.and_then(|n| n.parse().ok()).unwrap_or(0);
        let number = next_number(last, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs());
        let (items, parts) = in_parts(shelf, shelf.items()?)?;
        let raw = list::seal(&Library { by, name: name.into(), number, items, parts }, key)?;
        let now = Latest { by, number, list: Print::of(&raw) };
        shelf.set("library", std::str::from_utf8(&raw)?)?;
        shelf.set("newest", std::str::from_utf8(&list::seal(&now, key)?)?)?;
        shelf.set("list", &now.list.to_string())?;
        shelf.set("number", &number.to_string())?;
        shelf.set("name", name)?;
        shelf.set("changed", "0")?;
        shelf.set("signer", &signer)?;
    }
    shelf.commit()
}

/// A long shelf is kept in parts, so somebody who has the last one only asks for what changed.
fn in_parts(shelf: &Shelf, items: Vec<Item>) -> R<(Vec<Item>, Option<Vec<Print>>)> {
    if items.len() <= parts::SHORT {
        shelf.keep_parts(&[])?;
        return Ok((items, None));
    }
    let cut: Vec<_> = parts::cut(&items)?.into_iter().map(|raw| (Print::of(&raw), raw)).collect();
    shelf.keep_parts(&cut)?;
    Ok((vec![], Some(cut.into_iter().map(|(print, _)| print).collect())))
}
