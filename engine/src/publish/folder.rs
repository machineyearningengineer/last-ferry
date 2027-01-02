//! The folder somebody chose: whether it can be used, what's listed there already, and that nobody else is writing to it.
use super::{State, choice::Out, profile::shown, write};
use crate::{R, action::Asked, catalogue::limited, shelf::Shelf, theirs};
use ferry_core::{
    Print, SecretKey,
    format::{Item, Latest, Library, Release},
    http::Thing,
    list::{self, List},
    name::clean,
};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

/// GitHub Pages leaves out every name that begins with `_` unless this is there, and a print can begin with one.
pub(super) const NO_JEKYLL: &str = ".nojekyll";

/// What was listed there last, and who it said you are.
pub(super) struct Before {
    /// The notice, exactly as it is there.
    pub(super) raw: Vec<u8>,
    pub(super) latest: Latest,
    pub(super) library: Library,
    items: Vec<Item>,
}
pub(super) struct Folder {
    pub(super) at: PathBuf,
    /// It isn't there yet.
    pub(super) make: bool,
    pub(super) has: Option<Before>,
    /// What's listed there now.
    pub(super) listed: Vec<Out>,
    /// Nobody else writes to it until these are dropped.
    held: Vec<File>,
    /// It couldn't be held, so somebody else might.
    pub(super) shared: bool,
}

/// Where a file goes, by the address a reader asks for.
pub(super) fn place(at: &Path, thing: Thing) -> PathBuf {
    at.join(thing.path().trim_start_matches('/'))
}
/// Whether there's nothing in it but what a publish that was stopped would leave. Its notice goes last, so there isn't one.
fn empty(home: &Path, at: &Path) -> R<bool> {
    let parts = write::stopped(home, at).1;
    let part = |name: &str| parts.iter().any(|part| part == name);
    for e in fs::read_dir(at)? {
        let e = e?;
        let (name, kind) = (e.file_name(), e.file_type()?);
        let fine = match name.to_str().unwrap_or_default() {
            ".DS_Store" | NO_JEKYLL => true,
            "index.html" => kind.is_file() && fs::read_to_string(e.path()).is_ok_and(|text| write::ours(&text)),
            dir @ ("f" | "by") if kind.is_dir() => fs::read_dir(e.path())?.try_fold(true, |fine, e| -> R<bool> {
                let (e, name) = e.map(|e| (e.file_type(), e.file_name()))?;
                let name = name.to_str().unwrap_or_default();
                let ours = name == ".DS_Store" || part(name) || dir == "f" && Print::read(name).is_some();
                Ok(fine && ours && e?.is_file())
            })?,
            name => kind.is_file() && part(name),
        };
        if !fine {
            return Ok(false);
        }
    }
    Ok(true)
}
/// What you published there before. A folder that says it's yours and can't prove it is never written to.
fn before(at: &Path, key: &SecretKey) -> R<Option<Before>> {
    let notice = place(at, Thing::Newest(key.public()));
    if !notice.try_exists()? {
        return Ok(None);
    }
    // What's written there has to land there.
    for dir in ["f", "by"] {
        if fs::symlink_metadata(at.join(dir)).is_ok_and(|dir| dir.is_symlink()) {
            return Err(
                format!("“{dir}” in {} is a link to somewhere else. Choose another folder", at.display()).into()
            );
        }
    }
    let odd = |_| format!("What was published in {} is damaged. Choose another folder", at.display());
    let raw = limited(&notice, Latest::MOST)?;
    let (lock, latest): (u8, Latest) = list::open_with(&raw, key.public()).map_err(odd)?;
    if lock > key.lock() {
        return Err("That folder was signed with a newer key of yours. Restore your newest spare code first".into());
    }
    let get = |print: Print, most| {
        let raw = limited(&place(at, Thing::File(print)), most)?;
        if Print::of(&raw) == print { Ok(raw) } else { Err(ferry_core::Fault::Changed.into()) }
    };
    let odd = |e| format!("What was published in {} can’t be read ({e}). Choose another folder", at.display());
    let library: Library = list::open(&get(latest.list, Library::MOST).map_err(odd)?, key.public())?;
    let (_, items) = theirs::whole(key.public(), latest.list, get).map_err(odd)?;
    Ok(Some(Before { raw, latest, library, items }))
}

/// The folder to use: the one you chose if it's yours already or has nothing in it, and a new one inside it if not. Nothing is
/// made or written here, so looking changes nothing. To publish, `hold` keeps everybody else out from before it's read.
///
/// The one from before is still the one if you choose what it's in, even if you have a new name now.
pub(super) fn find(a: &Asked, shelf: &Shelf, state: &State, to: &Path, key: &SecretKey, hold: bool) -> R<Folder> {
    let mut to = to.canonicalize().map_err(|_| format!("There’s no folder at {}", to.display()))?;
    let last = Path::new(&state.to);
    if last.parent() == Some(&to) && place(last, Thing::Newest(key.public())).exists() {
        to = last.canonicalize()?;
    }
    let home = a.home.canonicalize()?;
    let inside = |at: &Path| [&shelf.root, &home].iter().any(|private| at.starts_with(private));
    if inside(&to) {
        return Err("Choose a folder outside your library. Everything in this one will be public".into());
    }
    let mut it = Folder { at: to.clone(), make: false, has: None, listed: vec![], held: vec![], shared: false };
    if it.open(a.home, key, hold)? {
        return it.read(shelf, state);
    }
    let name = clean(&super::profile::name(shelf)?.unwrap_or("Comics".into()));
    for n in 1..100 {
        it.at = to.join(if n == 1 { name.clone() } else { format!("{name} {n}") });
        if fs::symlink_metadata(&it.at).is_err() {
            it.make = true;
            return Ok(it);
        }
        // It can be a link, so where it goes is what counts.
        let Ok(at) = it.at.canonicalize() else { continue };
        if !at.is_dir() || inside(&at) || to.starts_with(&at) || shelf.root.starts_with(&at) || home.starts_with(&at) {
            continue;
        }
        it.at = at;
        if it.open(a.home, key, hold)? {
            return it.read(shelf, state);
        }
    }
    Err("Choose an empty folder".into())
}
/// The folder you published to last, to sign it again.
pub(super) fn last(shelf: &Shelf, state: &State, key: &SecretKey) -> R<Folder> {
    let at = PathBuf::from(&state.to);
    let mut it = Folder { at, make: false, has: None, listed: vec![], held: vec![], shared: false };
    it.hold();
    it.has = before(&it.at, key)?;
    if it.has.is_none() {
        return Err("The folder you published to isn’t there any more".into());
    }
    it.read(shelf, state)
}

impl Folder {
    /// Waits until no other program is publishing here. The folder itself is what's locked, so there's no file to upload. Some
    /// network folders can't be locked, and one that's synced is only locked on this computer.
    pub(super) fn hold(&mut self) {
        let held = File::open(&self.at).and_then(|dir| write::lock(&dir).map(|()| dir));
        self.shared |= held.is_err();
        self.held.extend(held);
    }
    /// Whether this one can be used.
    fn open(&mut self, home: &Path, key: &SecretKey, hold: bool) -> R<bool> {
        if hold {
            self.hold();
        }
        self.has = before(&self.at, key)?;
        Ok(self.has.is_some() || empty(home, &self.at)?)
    }
    /// Reads what's listed. Most of it is known from when it was published.
    fn read(mut self, shelf: &Shelf, state: &State) -> R<Folder> {
        for item in self.has.as_ref().map(|has| has.items.clone()).unwrap_or_default() {
            let known = state.all.iter().find(|out| out.item.release == item.release);
            let out = match known {
                Some(out) => Out { item, ..out.clone() },
                None => {
                    let (_, release) = self.release(shelf, &item)?.ok_or_else(|| self.lost(&item))?;
                    Out::new(item, &release)
                }
            };
            self.listed.push(out);
        }
        Ok(self)
    }
    /// With your key back on a new computer, the folder still knows what you said about yourself.
    pub(super) fn teach(&self, state: &mut State) {
        let fresh = state.shelf.is_none() && state.about.is_empty() && state.links.is_empty();
        if let Some(Before { library, .. }) = self.has.as_ref().filter(|_| fresh) {
            (state.about, state.links) = shown(library.about.as_deref(), library.links.as_deref().unwrap_or_default());
        }
    }
    pub(super) fn release(&self, shelf: &Shelf, item: &Item) -> R<Option<(Vec<u8>, Release)>> {
        let there = limited(&place(&self.at, Thing::File(item.release)), Release::MOST);
        let right = |raw: &Vec<u8>| Print::of(raw) == item.release;
        let raw = match there.ok().filter(right) {
            Some(raw) => Some(raw),
            None => shelf.release(&item.release)?.filter(right),
        };
        Ok(raw.map(|raw| list::open(&raw, item.from).map(|release| (raw, release))).transpose()?)
    }
    pub(super) fn lost(&self, item: &Item) -> String {
        let title = clean(item.title.as_deref().unwrap_or("a chapter"));
        format!("{title} isn’t on this device or in that folder any more. Choose the folder you published to before")
    }
}
