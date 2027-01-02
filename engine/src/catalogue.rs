//! Carry a signed shelf without a route, credentials, pages or local reading records.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::most,
    disk, find, known,
    line::Line,
    theirs,
};
use ferry_core::{
    Fault, Print, PublicKey,
    format::{Item, Latest},
    http::Thing,
    list::{self, List},
    name,
    verdict::follows,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
    fs::{self, File},
    io::Read,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

mod search;

pub(crate) const CATALOGUE: Action = Action {
    name: "catalogue",
    says: "Read a signed shelf offline or save its titles to a new folder. Anyone with the folder can read them",
    needs: &[
        Need { name: "key", kind: Kind::Text, must: true, says: "The trusted public key of the shelf owner" },
        Need {
            name: "path",
            kind: Kind::Text,
            must: true,
            says: "Catalogue folder, separate from your books and private data",
        },
        may("from", Kind::Text, "Save from a link to the same shelf"),
        may("saved", Kind::Yes, "Save from your last cached copy without contacting the shelf"),
        may("also", Kind::Text, "Search other trusted catalogues listed in a local JSON file"),
        may("since", Kind::Text, "Show only releases added since this earlier catalogue folder"),
        may("wait", Kind::Number, "With --since, wait up to 300 seconds for a new list"),
        may("expect", Kind::Text, "Require this exact list fingerprint"),
        may("words", Kind::Text, "Part of a series, title or chapter label"),
        may("skip", Kind::Number, "How many matching entries to skip"),
        may("most", Kind::Number, "How many to show, up to 500. 50 unless you say otherwise"),
    ],
    does: Does::Keys,
    run: catalogue,
};

pub(crate) fn limited(path: &Path, most: u64) -> R<Vec<u8>> {
    let info = fs::symlink_metadata(path)?;
    if !info.is_file() || info.len() > most {
        return Err("Expected a regular catalogue file within the size limit".into());
    }
    let mut bytes = vec![];
    File::open(path)?.take(most + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(Fault::TooBig.into());
    }
    Ok(bytes)
}
fn directory(path: &Path) -> R<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err("Expected a catalogue directory".into());
    }
    Ok(())
}

fn destination(a: &Asked, path: &str, save: bool) -> R<PathBuf> {
    let path = Path::new(path);
    if path.as_os_str().is_empty() {
        return Err("Choose a catalogue folder".into());
    };
    let dir = if save {
        if path.try_exists()? {
            return Err("Choose a new folder for the catalogue".into());
        }
        std::path::absolute(path)?
            .parent()
            .ok_or("Choose a folder name")?
            .canonicalize()?
            .join(path.file_name().ok_or("Choose a folder name")?)
    } else {
        directory(path)?;
        path.canonicalize()?
    };
    disk::make(a.home)?;
    for root in [a.folder.canonicalize()?, a.home.canonicalize()?] {
        if dir.starts_with(&root) || root.starts_with(&dir) {
            return Err("Keep catalogues separate from books and private data".into());
        }
    }
    Ok(dir)
}

struct Catalogue {
    notice: Vec<u8>,
    latest: (u8, Latest),
    name: String,
    items: Vec<Item>,
    files: BTreeMap<String, Vec<u8>>,
}
impl Catalogue {
    fn read(
        key: PublicKey,
        expected: Option<Print>,
        notice: Vec<u8>,
        save: bool,
        mut get: impl FnMut(Print, u64) -> R<Vec<u8>>,
    ) -> R<Self> {
        let latest: (u8, Latest) = list::open_with(&notice, key)?;
        if expected.is_some_and(|id| id != latest.1.list) {
            return Err("The catalogue does not match the expected list".into());
        }
        let mut files = BTreeMap::new();
        let (name, items) = theirs::whole(key, latest.1.list, |id, most| {
            let bytes = get(id, most)?;
            if Print::of(&bytes) != id {
                return Err(Fault::Changed.into());
            }
            if save {
                files.insert(id.to_string(), bytes.clone());
            }
            Ok(bytes)
        })?;
        Ok(Self { notice, latest, name, items, files })
    }
    // Publish the notice last. A partial copy can never be mistaken for a completed catalogue.
    fn save(&self, dir: &Path) -> R<()> {
        fs::DirBuilder::new().mode(0o700).create(dir)?;
        let files = dir.join("f");
        disk::make(&files)?;
        for (id, raw) in &self.files {
            disk::secret(&files.join(id), raw)?;
        }
        let by = dir.join("by");
        disk::make(&by)?;
        disk::secret(&by.join(format!("{}.json", self.latest.1.by)), &self.notice)
    }
    fn show(&self, a: &Asked, previous: Option<&Self>) -> R<Answer> {
        let mut filter = search::Filter::new(a);
        let skip = usize::try_from(a.number("skip").unwrap_or_default()).unwrap_or(usize::MAX);
        let limit = most(a);
        let mut entries = vec![];
        let mut total = 0usize;
        let latest = &self.latest.1;
        let mut text = format!("{} · {}\nList {}", name::clean(&self.name), latest.number, latest.list);
        let heading = text.len();
        let mut old = HashSet::new();
        let mut seen = HashSet::new();
        let mut unchanged = 0;
        if let Some(before) = previous {
            old.extend(before.items.iter().map(|i| i.release));
        }
        for item in &self.items {
            if previous.is_some() {
                if !seen.insert(item.release) {
                    continue;
                }
                if old.remove(&item.release) {
                    unchanged += 1;
                    continue;
                }
            }
            let fields = [&item.series, &item.title, &item.label];
            if !filter.accepts(fields, || {
                entries.clear();
                text.truncate(heading);
                total = 0;
            }) {
                continue;
            }
            total += 1;
            if total <= skip || entries.len() >= limit {
                continue;
            }
            let words = fields.into_iter().flatten().map(|v| name::clean(v)).collect::<Vec<_>>().join(" · ");
            writeln!(text, "\n{words}")?;
            write!(text, "{}", item.release)?;
            entries.push(item);
        }
        let end = skip.saturating_add(entries.len());
        let next = (end < total).then_some(end);
        write!(text, "\n{} of {total} matches", entries.len())?;
        if let Some(offset) = next {
            write!(text, " · continue with --skip {offset}")?;
        }
        let mut data = json!({"by":latest.by,"number":latest.number,"list":latest.list,"name":self.name,"total":total,"items":entries,"next":next});
        if previous.is_some() {
            let added = seen.len() - unchanged;
            let removed = old.len();
            data["added"] = json!(added);
            data["removed"] = json!(removed);
            data["unchanged"] = json!(unchanged);
            write!(text, "\n{added} added · {removed} removed · {unchanged} unchanged")?;
        }
        Ok(filter.answer(data, text, total))
    }
}
fn catalogue(a: &Asked) -> R<Answer> {
    let key = a.text("key").and_then(PublicKey::read).ok_or("Use the shelf owner's public key")?;
    let expected = a.text("expect").map(|v| Print::read(v).ok_or("Use the list fingerprint")).transpose()?;
    let saved = a.yes("saved");
    let from = a.text("from");
    if saved && from.is_some() {
        return Err("Choose either --saved or --from".into());
    }
    let save = saved || from.is_some();
    let wait = a.number("wait");
    if a.text("also").is_some() && (save || wait.is_some() || a.text("since").is_some()) {
        return Err("Use --also only with local catalogues and without --since or --wait".into());
    }
    let path = destination(a, a.text("path").unwrap_or_default(), save)?;
    if wait.is_some() && (saved || a.text("since").is_none() || wait.unwrap_or_default() > 300) {
        return Err("Use --wait with --since and a live folder or link, up to 300 seconds".into());
    }
    if let Some(file) = a.text("also") {
        return search::together(a, key, path, expected, Path::new(file));
    }
    let before = if let Some(dir) = a.text("since") {
        let dir = destination(a, dir, false)?;
        Some(local(key, &dir, None, false, None)?)
    } else {
        None
    };
    let poll =
        before.as_ref().map(|c| (c.latest.1.list, Instant::now() + Duration::from_secs(wait.unwrap_or_default())));
    let catalogue = if let Some(link) = from {
        let place = known::place(a.home, link)?;
        if place.by != key {
            return Err("The link names another shelf".into());
        }
        let mut line = Line::new(place);
        line.wait_for_a_place(a.say, None)?;
        let notice = watch(key, poll, || line.get(Thing::Newest(key), Latest::MOST))?;
        Catalogue::read(key, expected, notice, true, |id, most| line.get(Thing::File(id), most))?
    } else if saved {
        local(key, &theirs::kept(a.home, key), expected, true, None)?
    } else {
        local(key, &path, expected, false, poll)?
    };
    if before.as_ref().is_some_and(|c| c.latest.1.shelf.is_some() && c.latest.1.shelf != catalogue.latest.1.shelf) {
        return Err("Choose a previous catalogue from the same shelf".into());
    }
    follows(before.as_ref().map(|c| &c.latest), &catalogue.latest)?;
    // Serialize the comparison and update, without holding the lock during a network request.
    let pins = a.home.join("catalogues");
    disk::make(&pins)?;
    let _guard = disk::turn(&pins, &key.to_string())?;
    let pin = pins.join(key.to_string());
    check_pin(a.home, key, &catalogue.latest)?;
    known::check(a.home, &catalogue.latest)?;
    if save {
        catalogue.save(&path)?;
    }
    save_pin(&pin, &catalogue.latest.1, &catalogue.notice)?;
    catalogue.show(a, before.as_ref())
}
fn save_pin(pin: &Path, latest: &Latest, notice: &[u8]) -> R<()> {
    let scope = latest.shelf.map_or_else(|| "legacy".into(), |id| id.to_string());
    disk::secret(&pin.with_extension(scope), notice)?;
    disk::secret(pin, notice)
}
pub(crate) fn check_pin(home: &Path, key: PublicKey, now: &(u8, Latest)) -> R<()> {
    let pin = home.join("catalogues").join(key.to_string());
    let scope = now.1.shelf.map_or_else(|| "legacy".into(), |id| id.to_string());
    for path in [pin.with_extension(scope), pin] {
        if path.try_exists()? {
            let old = list::open_with::<Latest>(&limited(&path, Latest::MOST)?, key)?;
            if old.0 > now.0 || old.1.shelf == now.1.shelf {
                follows(Some(&old), now)?;
            }
        }
    }
    Ok(())
}

type Poll = Option<(Print, Instant)>;
fn watch(key: PublicKey, poll: Poll, mut get: impl FnMut() -> R<Vec<u8>>) -> R<Vec<u8>> {
    let mut bytes = get()?;
    if let Some((id, end)) = poll {
        while Instant::now() < end && list::open_with::<Latest>(&bytes, key)?.1.list == id {
            std::thread::sleep(Duration::from_secs(1).min(end.saturating_duration_since(Instant::now())));
            bytes = get()?;
        }
    }
    Ok(bytes)
}
fn local(key: PublicKey, path: &Path, expected: Option<Print>, saved: bool, poll: Poll) -> R<Catalogue> {
    let (at, files) = if saved {
        let notice = path.join("latest");
        if !notice.try_exists()? {
            return Err("No signed catalogue cached yet. Copy this shelf first".into());
        }
        (notice, path.to_owned())
    } else {
        directory(&path.join("by"))?;
        (path.join("by").join(format!("{key}.json")), path.join("f"))
    };
    directory(&files)?;
    let notice = watch(key, poll, || limited(&at, Latest::MOST))?;
    Catalogue::read(key, expected, notice, saved, |id, most| limited(&files.join(id.to_string()), most))
}

/// A shelf name or title containing a fingerprint is not an offer to serve that chapter.
pub(crate) fn offers(home: &Path, key: PublicKey, author: PublicKey, id: Print) -> bool {
    let cache = theirs::kept(home, key);
    let check = || -> R<bool> {
        let notice = limited(&cache.join("latest"), Latest::MOST)?;
        let c = Catalogue::read(key, None, notice, false, |p, n| limited(&cache.join(p.to_string()), n))?;
        check_pin(home, key, &c.latest)?;
        known::check(home, &c.latest)?;
        Ok(c.items.iter().any(|item| item.release == id && item.from == author))
    };
    check().unwrap_or(false)
}
