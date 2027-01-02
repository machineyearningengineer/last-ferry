//! Having somebody's whole shelf on yours, without its pages. Only the signed lists and a cover for each series come at
//! first. A chapter's pages come when you open it. That's how the same library is on all your devices, even a small one.
use crate::{
    R, answers,
    coming::{self, Note},
    copy::{Copier, Done, link, room},
    devices, known,
    line::Line,
    page,
    part::Part,
    shelf::{Found, Stamp, same},
    theirs::{chapter, newest},
};
use ferry_core::{Print, PublicKey, format::Item, name};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
};

/// How many lists to fetch before showing them.
const SOME: usize = 50;

impl Copier<'_> {
    /// Lists everything on somebody's shelf that isn't here, and forgets whatever they took off it. If nothing changed
    /// since last time, that's one small question.
    pub(crate) fn follow(&self, from: &str, fallback: Option<&str>, done: &mut Done) -> R<()> {
        let (shelf, place) = (self.shelf, known::place(self.home, from)?);
        let key = place.by;
        let mut line = Line::new(place.clone());
        let reached = line.wait_for_a_place(self.say, fallback)?;
        done.fallback_used = place.host != reached.host;
        let place = reached;
        let (now, name, items) = newest(&mut line, self.home, key)?;
        let scope = now.1.shelf.map(|p| p.to_string()).unwrap_or_default();
        devices::hear_first(self.shelf, self.home, from)?;
        done.name = name::clean(&name);
        shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        let (mark, list) = (format!("follow {key} {scope}"), now.1.list.to_string());
        // Before we stop, because they may have sent a new invitation when nothing on their shelf had changed.
        known::remember(self.home, &place, &now)?;
        // The list and its missing covers move together, including when unfollow clears the mark.
        let saved = shelf.own(&mark)?;
        let mut lines = saved.as_deref().unwrap_or_default().lines();
        let unchanged = lines.next() == Some(list.as_str());
        let mut pending: HashSet<_> = lines.filter_map(Print::read).collect();
        if unchanged {
            if pending.is_empty() {
                return Ok(());
            }
            let next = self.covers(&mut line, key, &pending, &pending, list)?;
            return if Some(&next) == saved.as_ref() { Ok(()) } else { shelf.set(&mark, &next) };
        }

        let theirs: HashSet<Print> = items.iter().map(|item| item.release).collect();
        pending.retain(|p| theirs.contains(p));
        // If interrupted between saving a batch and recording its covers, recover from the
        // waiting lists we already visit on a changed shelf.
        if saved.is_some() {
            shelf.unset(&mark)?;
        }
        // They're dropped last, so where you were in one can come along to the one that's there now.
        let previous = shelf.unique_to(&key.to_string(), &scope)?;
        let mut leaving = shelf.asleep()?;
        leaving.retain(|p| {
            if theirs.contains(p) {
                if saved.is_none() {
                    pending.insert(*p);
                }
                return false;
            }
            if !previous.contains(p) {
                return false;
            }
            let note = coming::Note::open(&shelf.root, *p);
            note.and_then(|note| link(&note.from).ok()).is_some_and(|place| place.by == key)
        });

        let (mut turn, mut listed) = (0, HashSet::new());
        for some in items.chunks(SOME) {
            // Only speculate about new releases. A known twin may need to be looked up again
            // after a removal. Leave that decision and all changes to the shelf in list order.
            if !place.plain {
                let mut files = vec![];
                for item in some {
                    let p = item.release;
                    if !listed.contains(&p)
                        && !files.contains(&p)
                        && shelf.twin(&p)?.is_none()
                        && shelf.release(&p)?.is_none()
                    {
                        files.push(p);
                    }
                }
                line.ahead(&files);
            }
            let mut new = vec![];
            for item in some {
                turn += 1;
                if let Some((raw, title)) = self.wanted(&mut line, item, &mut listed, &leaving, done)? {
                    let series = item.series.as_deref().map(name::clean);
                    let (release, by, from) = (item.release, item.from, place.link());
                    new.push((Note { release, by, from, title, series, turn, asleep: true }, raw));
                }
            }
            room(&shelf.root, new.iter().map(|(_, raw)| raw.len() as u64 * 2).sum(), self.keep)?;
            self.save(&mut new, done)?;
            done.queued += new.len();
            pending.extend(new.iter().map(|(note, _)| note.release));
        }
        shelf.lists(&key.to_string(), &scope, &items.iter().map(|item| item.release).collect::<Vec<_>>())?;
        self.leave(&leaving)?;
        let list = self.covers(&mut line, key, &pending, &theirs, list)?;
        done.any()?;
        // One that couldn't be read may be fine next time, so look again even if their shelf hasn't changed.
        if done.unreadable.is_empty() { shelf.set(&mark, &list) } else { Ok(()) }
    }
    /// Forgets some that nobody has the pages of any more.
    fn leave(&self, some: &[Print]) -> R<()> {
        if some.is_empty() {
            return Ok(());
        }
        let change = self.shelf.begin()?;
        for note in some.iter().filter_map(|p| coming::Note::open(&self.shelf.root, *p)) {
            coming::drop(self.shelf, &note)?;
            self.shelf.unfollow()?;
        }
        change.commit()
    }
    /// Whether these pages are here, or listed by somebody who still has them. What you removed from all your devices isn't
    /// listed again because somebody still has it.
    fn settled(&self, pages: &Print, leaving: &[Print]) -> R<bool> {
        let same = self.shelf.asleep_like(pages)?;
        self.leave(&same.into_iter().filter(|p| leaving.contains(p)).collect::<Vec<_>>())?;
        self.shelf.settled(pages)
    }
    /// Its list, unless it's here already. The same pages signed by somebody else are the same chapter.
    /// One chapter can be in two series there, so `listed` is what this list already had.
    fn wanted(
        &self,
        line: &mut Line,
        item: &Item,
        listed: &mut HashSet<Print>,
        leaving: &[Print],
        done: &mut Done,
    ) -> R<Option<(Vec<u8>, String)>> {
        let (shelf, twin) = (self.shelf, item.release);
        let known = shelf.twin(&twin)?;
        if !listed.insert(item.release)
            || shelf.release(&item.release)?.is_some()
            || known.map(|p| self.settled(&p, leaving)).transpose()? == Some(true)
        {
            done.had += 1;
            return Ok(None);
        }
        let (raw, list) = match chapter(line, item)? {
            Ok(both) => both,
            Err(odd) => {
                done.unreadable.push(odd);
                return Ok(None);
            }
        };
        let print = same(list.files.iter().map(|p| p.print));
        if self.settled(&print, leaving)? || !listed.insert(print) {
            shelf.set_twin(&twin, &print)?; // so its list isn't fetched again each time their shelf changes
            done.had += 1;
            return Ok(None);
        }
        Ok(Some((raw, name::clean(&list.title))))
    }
    /// Puts them on the shelf, with none of their pages yet.
    pub(crate) fn save(&self, new: &mut [(Note, Vec<u8>)], done: &mut Done) -> R<()> {
        let root = &self.shelf.root;
        self.keep_to_you(new, done)?;
        new.iter().try_for_each(|(note, raw)| note.save(self.shelf, raw))?;
        let change = self.shelf.begin()?;
        for (note, _) in new {
            let at = note.at(root);
            self.shelf.save(&at, Stamp::of(&fs::metadata(&at)?), &coming::open(&at)?)?;
        }
        change.commit()
    }
    /// Somebody else's book is private here until you choose to share it. That's settled before any of it is written down,
    /// so no guest of yours can hear of it first. What you published, or have on another device, is already yours.
    fn keep_to_you(&self, new: &mut [(Note, Vec<u8>)], done: &mut Done) -> R<()> {
        let Some((first, _)) = new.first() else { return Ok(()) };
        let yours = devices::yours(self.shelf)?;
        if yours.contains(&link(&first.from)?.by) {
            return Ok(());
        }
        let wants = |note: &Note| (note.by, note.series.as_ref().unwrap_or(&note.title).clone());
        let others = || new.iter().map(|(note, _)| note).filter(|note| !yours.contains(&note.by));
        let spots = self.shelf.spots(&done.name, others().map(wants).collect())?;
        for (note, _) in new.iter_mut() {
            if let Some(spot) = spots.get(&wants(note)) {
                note.series = Some(spot.folder.clone());
                if spot.private {
                    done.private.insert(spot.folder.clone());
                }
            }
        }
        Ok(())
    }

    /// The first page we can show of each series that has none yet.
    fn covers(
        &self,
        line: &mut Line,
        key: PublicKey,
        pending: &HashSet<Print>,
        allowed: &HashSet<Print>,
        mut mark: String,
    ) -> R<String> {
        let mut series = BTreeSet::new();
        for release in pending {
            if let Some(id) = self.shelf.remote_series(release)? {
                series.insert(id);
            }
        }
        for id in series {
            let Some(work) = self.shelf.first_in(id)? else { continue };
            let work = self.shelf.latest(work)?;
            let Some(release) = work.release.filter(|p| allowed.contains(p)) else { continue };
            let Some(cover) = work.cover else { continue };
            if coming::shows(self.shelf, &cover) {
                continue;
            }
            let Some(note) = coming::Note::open(&self.shelf.root, release) else { continue };
            if !note.asleep || !link(&note.from).is_ok_and(|place| place.by == key) {
                continue;
            }
            let Some(first) = self.shelf.pages_of(work.id)?.into_iter().find(Found::opens).map(|f| f.page()) else {
                continue;
            };
            let mut part = Part::open(&self.shelf.root, &note, &first.print)?;
            // A cover is optional. Keep its release for a retry, never a path or an address.
            if !note.held(&self.shelf.root) && page::one(line, &first, &mut part).is_ok() {
                part.finish(None)?;
            } else {
                mark.push('\n');
                mark.push_str(&release.to_string());
            }
        }
        Ok(mark)
    }
}
