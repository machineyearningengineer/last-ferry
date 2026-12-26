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
use ferry_core::{Print, format::Item, name};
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
        let (key, seen) = (place.by, known::seen(self.home, place.by));
        let mut line = Line::new(place.clone());
        let reached = line.wait_for_a_place(self.say, fallback)?;
        done.fallback_used = place.host != reached.host;
        let place = reached;
        let (now, name, items) = newest(&mut line, self.home, key, seen.as_ref())?;
        devices::hear_first(self.shelf, self.home, from)?;
        done.name = name::clean(&name);
        shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        let (mark, list) = (format!("follow {key}"), now.1.list.to_string());
        // Before we stop, because they may have sent a new invitation when nothing on their shelf had changed.
        known::remember(self.home, &place, &now)?;
        if shelf.own(&mark)?.as_ref() == Some(&list) {
            return Ok(());
        }

        let theirs: HashSet<Print> = items.iter().map(|item| item.release).collect();
        // They're dropped last, so where you were in one can come along to the one that's there now.
        let mut leaving = shelf.asleep()?;
        leaving.retain(|p| {
            let note = Some(p).filter(|p| !theirs.contains(p)).and_then(|p| coming::find(&shelf.root, p));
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
            self.save(&new)?;
            done.queued += new.len();
            self.covers(&mut line, &new)?;
        }
        shelf.lists(&key.to_string(), &items.iter().map(|item| item.release).collect::<Vec<_>>())?;
        self.leave(&leaving)?;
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
        for note in some.iter().filter_map(|p| coming::find(&self.shelf.root, p)) {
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
    pub(crate) fn save(&self, new: &[(Note, Vec<u8>)]) -> R<()> {
        let root = &self.shelf.root;
        new.iter().try_for_each(|(note, raw)| note.save(self.shelf, raw))?;
        let change = self.shelf.begin()?;
        for (note, _) in new {
            let at = note.at(root);
            self.shelf.save(&at, Stamp::of(&fs::metadata(&at)?), &coming::open(&at)?)?;
        }
        change.commit()
    }

    /// The first page we can show of each series that has none yet.
    fn covers(&self, line: &mut Line, new: &[(Note, Vec<u8>)]) -> R<()> {
        let works = new.iter().filter_map(|(note, _)| self.shelf.work_of(&note.release).transpose());
        let ids: Vec<i64> = works.map(|w| w.map(|w| w.id)).collect::<R<_>>()?;
        for id in self.shelf.series_with(&ids)?.into_iter().collect::<BTreeSet<_>>() {
            let Some(work) = self.shelf.first_in(id)? else { continue };
            let work = self.shelf.latest(work)?;
            let Some(first) = self.shelf.pages_of(work.id)?.into_iter().find(Found::opens).map(|f| f.page()) else {
                continue;
            };
            let Some(note) = work.release.and_then(|p| coming::find(&self.shelf.root, &p)) else { continue };
            if coming::shows(self.shelf, &first.print) {
                continue;
            }
            let mut part = Part::open(&self.shelf.root, &note, &first.print)?;
            // It's only a cover, so a shelf without one is still a shelf.
            if page::one(line, &first, &mut part).is_ok() {
                part.finish(None)?;
            }
        }
        Ok(())
    }
}
