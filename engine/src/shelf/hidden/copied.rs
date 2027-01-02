//! What you keep from a server or copy from somebody else is yours alone until you share it. A book is known by who signed
//! it, not by who sent it, so it makes no difference which of its readers you got it from.
use super::{CHOICE, Fact, HOLDS, Known, SERVER, Shelf};
use crate::{R, find::plain};
use ferry_core::{PublicKey, name};
use ferry_integrations::copied::{Folder, Start, start};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

/// The most of a shelf's name to put beside a folder's.
const CALLED: usize = 40;

/// Where a series goes, and whether only you see it there.
#[derive(Clone)]
pub(crate) struct Spot {
    /// The folder, from the top of the shelf.
    pub(crate) folder: String,
    pub(crate) private: bool,
}
/// A series that's here, or is about to be.
struct Row {
    id: Option<i64>,
    place: Vec<u8>,
    private: bool,
}
/// Every series by what it's called, and by what its folder is called.
struct Names(Vec<Row>, HashMap<String, Vec<usize>>);
impl Names {
    fn add(&mut self, row: Row, title: &str) {
        let place = String::from_utf8_lossy(&row.place);
        let folder = place.strip_suffix('/').and_then(|place| place.rsplit('/').next()).map(plain);
        let n = self.0.len();
        for name in HashSet::from([Some(plain(title)), folder]).into_iter().flatten() {
            self.1.entry(name).or_default().push(n);
        }
        self.0.push(row);
    }
    fn called(&self, name: &str) -> Vec<&Row> {
        self.1.get(&plain(name)).into_iter().flatten().filter_map(|n| self.0.get(*n)).collect()
    }
}

impl Shelf {
    /// Keeps a folder private before anything from a server is put in it, and remembers which server. If you chose that
    /// for it yourself, there's nothing to add.
    pub(crate) fn keep_from(&self, place: &[u8], server: &str) -> R<()> {
        let change = self.begin()?;
        self.mark_from(place, server)?;
        change.commit()
    }
    fn mark_from(&self, place: &[u8], from: &str) -> R<()> {
        if self.choice_for(place)? == Some(true) {
            return Ok(());
        }
        let (at, (about, id)) = (self.tick()?, self.folder_of(place));
        self.keep(&Fact { about: CHOICE.into(), what: SERVER.into(), spot: id, value: from.into(), at })?;
        self.says(CHOICE, id, HOLDS, at)?;
        self.says(&about, 0, &id.to_string(), at)?;
        Ok(())
    }
    /// What the choice a folder goes by says: private, or shared. Nothing, if there isn't one.
    fn choice_for(&self, place: &[u8]) -> R<Option<bool>> {
        let said = self.goes_by(place)?.map_or(Ok(None), |id| self.said(CHOICE, id))?;
        Ok(said.map(|(value, _)| value == HOLDS))
    }
    /// Finds the folder for each series by each publisher, from a shelf called `name`. A new one is marked private here,
    /// before anything can be put in it.
    pub(crate) fn spots(
        &self,
        name: &str,
        wanted: HashSet<(PublicKey, String)>,
    ) -> R<HashMap<(PublicKey, String), Spot>> {
        let change = self.begin()?;
        let mut names = Names(vec![], HashMap::new());
        let read = |r: &rusqlite::Row| {
            // One that nobody has checked yet says it's private, and may be something you share.
            let private = r.get::<_, bool>(3)? && r.get::<_, bool>(4)?;
            Ok((Row { id: Some(r.get(0)?), place: r.get(1)?, private }, r.get::<_, String>(2)?))
        };
        for (row, title) in self.db.all("select id, place, title, private, checked from series", [], read)? {
            names.add(row, &title);
        }
        // Two shelves that were never named would both be called the same.
        let name = name::clean(name);
        let called =
            if self.own("name")?.as_ref() == Some(&name) || name == crate::sign::UNNAMED { "copied" } else { &name };
        let called: String = called.chars().take(CALLED).collect();
        let (mut all, mut wanted) = (HashMap::new(), wanted.into_iter().collect::<Vec<_>>());
        wanted.sort_by_cached_key(|(by, title)| (title.clone(), by.to_string()));
        for (by, title) in wanted {
            let spot = self.spot(&mut names, by, &title, called.trim_end())?;
            all.insert((by, title), spot);
        }
        change.commit()?;
        Ok(all)
    }
    fn spot(&self, names: &mut Names, by: PublicKey, title: &str, called: &str) -> R<Spot> {
        let key = by.to_string();
        for n in 0..1000 {
            let label = match n {
                0 => title.to_string(),
                1 => format!("{title} ({called})"),
                _ => format!("{title} ({called} {n})"),
            };
            let (mut rows, new) =
                (names.called(&label), Row { id: None, place: format!("{label}/").into(), private: false });
            // You may have shared it, and taken all of it out since. That still says whose it was.
            if rows.is_empty() && self.choice_for(&new.place)? == Some(false) {
                rows.push(&new);
            }
            let folders = rows.iter().map(|row| self.seen_as(row, &key)).collect::<R<Vec<_>>>()?;
            let (place, private): (Vec<u8>, bool) = match start(&folders) {
                Start::Join(n) => {
                    let (row, folder) = rows.get(n).zip(folders.get(n)).ok_or("That folder is gone")?;
                    (row.place.clone(), folder.private)
                }
                Start::Alone => (new.place.clone(), true),
                Start::Beside => match self.next_to_yours(names, &key, title)?.filter(|_| n == 0) {
                    Some((row, private)) => (row.place.clone(), private),
                    None => continue,
                },
            };
            if private {
                self.mark_from(&place, &format!("{key} {called}"))?;
            }
            let folder = String::from_utf8(place.clone())?.trim_end_matches('/').to_string();
            if rows.is_empty() {
                names.add(Row { id: None, place, private }, &label);
            }
            return Ok(Spot { folder, private });
        }
        Err("Too many folders have that name".into())
    }
    /// The folder this publisher's series already has beside yours. It's called after whoever it came from the first time.
    fn next_to_yours<'a>(&self, names: &'a Names, key: &str, title: &str) -> R<Option<(&'a Row, bool)>> {
        let start_of = format!("{title} (");
        let (mut rows, mut folders) = (vec![], vec![]);
        for row in &names.0 {
            let place = String::from_utf8_lossy(&row.place);
            let Some(rest) = place.strip_prefix(&start_of) else { continue };
            let from = self.server_of(&row.place)?;
            let Some((by, called)) = from.as_deref().and_then(|from| from.split_once(' ')) else { continue };
            if by == key && rest.starts_with(called) {
                folders.push(self.seen_as(row, key)?);
                rows.push(row);
            }
        }
        let Start::Join(n) = start(&folders) else { return Ok(None) };
        Ok(rows.get(n).copied().zip(folders.get(n).map(|folder| folder.private)))
    }
    /// Choices made for a copy on another device that hide nothing here. A pack doesn't say who made a choice, so these
    /// would hide your own books from everybody wherever it's opened.
    pub(crate) fn only_elsewhere(&self) -> R<HashSet<i64>> {
        let sql = "select c.spot from yours.fact c join yours.fact s on s.about = c.about and s.spot = c.spot
            where c.about = ? and c.what = 'private' and c.value = ? and s.what = ? and s.at >= c.at";
        let mut all: HashSet<i64> =
            self.db.all(sql, rusqlite::params![CHOICE, HOLDS, SERVER], |r| r.get(0))?.into_iter().collect();
        if all.is_empty() {
            return Ok(all);
        }
        for series in self.private()? {
            let here = self.choices(&Known::of(&series))?.into_iter().map(|one| one.id);
            let here: HashSet<i64> = here.chain(self.goes_by(&series.place)?).collect();
            all.retain(|id| !here.contains(id));
        }
        Ok(all)
    }
    fn seen_as(&self, row: &Row, by: &str) -> R<Folder> {
        let opens =
            row.place.ends_with(b"/") && std::str::from_utf8(&row.place).is_ok_and(|at| Path::new(at).is_relative());
        Ok(Folder {
            opens,
            private: row.private || self.choice_for(&row.place)? == Some(true),
            theirs: self.is_from(row, by)?,
            copied: self.server_of(&row.place)?.is_some(),
        })
    }
    /// Whether it was first copied from this publisher, or has a chapter of theirs.
    fn is_from(&self, row: &Row, by: &str) -> R<bool> {
        if self.server_of(&row.place)?.is_some_and(|from| from.split(' ').next() == Some(by)) {
            return Ok(true);
        }
        let sql = "select 1 from work where part = ? and \"by\" = ? and away = 0 limit 1";
        let has = row.id.map(|id| self.db.one(sql, rusqlite::params![id, by], |_| Ok(()))).transpose()?;
        Ok(has.flatten().is_some())
    }
}
