//! Check the chapter lists and make sure the whole copy fits before waking or adding anything.
use super::{Copier, Done, Line, room, weight};
use crate::{
    R, answers,
    coming::{self, Note},
    devices, disk, known,
    scan::{self, Look},
    shelf::same,
    size,
    theirs::{Odd, chapter, kept, newest},
};
use ferry_core::{
    Print,
    format::{Item, Release},
    name,
};
use std::collections::HashSet;

/// Ask for this many chapter lists at a time, reading and checking each answer in order.
const LISTS: usize = 64;

/// What becomes of each chapter on their shelf. It's always exactly one of these, and each is counted, so the numbers we
/// show add up to what they have.
enum Fate {
    New(Vec<u8>, Box<Release>),
    /// Its list is here. Now somebody wants its pages too, and this is what they take up.
    Asleep(Note, u64),
    Coming,
    Had,
    Gone,
    Unreadable(Odd),
}

impl Fate {
    /// The space used when the queue finishes and the largest chapter still being assembled.
    fn account(&self, need: u64, biggest: u64) -> (u64, u64) {
        let size = match self {
            Fate::New(raw, list) => weight(raw, list),
            Fate::Asleep(_, size) => *size,
            _ => return (need, biggest),
        };
        (need.saturating_add(size), size.max(biggest))
    }
}

impl Copier<'_> {
    /// Asks for everything on somebody's shelf that isn't here. Nothing is fetched yet.
    pub(crate) fn queue(&self, from: &str, fallback: Option<&str>, done: &mut Done) -> R<()> {
        let (root, place) = (&self.shelf.root, known::place(self.home, from)?);
        let key = place.by;
        scan::scan(self.shelf, Look::New, None)?;
        let mut line = Line::new(place.clone());
        let reached = match line.wait_for_a_place(self.say, fallback) {
            // What they published may still be on the shelf of somebody who copied it.
            Err(e) if line.dial_failed && kept(self.home, key).join("latest").exists() => {
                return Err(
                    format!("{e}. If you know somebody who kept a copy, ask for an invitation to theirs").into()
                );
            }
            reached => reached?,
        };
        done.fallback_used = place.host != reached.host;
        let place = reached;
        let (now, name, items) = newest(&mut line, self.home, key)?;
        let scope = now.1.shelf.map(|p| p.to_string()).unwrap_or_default();
        devices::hear_first(self.shelf, self.home, from)?;
        done.name = name::clean(&name);
        self.shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        let coming = coming::all(self.shelf)?;
        let known: HashSet<Print> = coming.iter().map(|n| n.release).collect();
        let (mut new, mut woken, mut turn) = (vec![], vec![], coming.last().map_or(0, |n| n.turn));
        let (mut need, mut biggest, mut listed) = (0u64, 0, HashSet::new());
        let theirs: Vec<Print> = items.iter().map(|item| item.release).collect();
        let mut items = items.into_iter();
        while !items.as_slice().is_empty() {
            let mut files = vec![];
            let mut planned = vec![];
            for item in items.by_ref().take(LISTS) {
                // One chapter can be in two series there. It's kept once here.
                let local = if listed.insert(item.release) { self.local(&item, &known)? } else { Some(Fate::Had) };
                if local.is_none() {
                    files.push(item.release);
                }
                planned.push((item, local));
            }
            line.ahead(&files);
            for (item, local) in planned {
                let fate = match local {
                    Some(fate) => fate,
                    None => self.fate(&mut line, &item)?,
                };
                (need, biggest) = fate.account(need, biggest);
                match fate {
                    Fate::New(raw, list) => {
                        turn += 1;
                        let (title, series) = (name::clean(&list.title), item.series.map(|s| name::clean(&s)));
                        let (release, by, from) = (item.release, item.from, place.link());
                        new.push((Note { release, by, from, title, series, turn, asleep: false }, raw));
                    }
                    Fate::Asleep(note, _) => woken.push(note),
                    Fate::Coming => done.coming += 1,
                    Fate::Had => done.had += 1,
                    Fate::Gone => done.gone += 1,
                    Fate::Unreadable(odd) => done.unreadable.push(odd),
                }
            }
        }
        known::remember(self.home, &place, &now)?;
        // Pages wait beside the queue until their chapter is whole, so for a moment one of them is here twice.
        room(root, need.saturating_add(biggest), self.keep)?;
        if !new.is_empty() {
            (self.say)(&format!("{} to copy, {}. {} free", new.len(), size(need), size(disk::free(root)?)));
        }
        done.queued = new.len() + woken.len();
        woken.iter().try_for_each(|note| note.wake(self.shelf))?;
        self.save(&mut new, done)?;
        self.shelf.lists(&key.to_string(), &scope, &theirs)?;
        done.any()
    }

    fn local(&self, item: &Item, known: &HashSet<Print>) -> R<Option<Fate>> {
        if known.contains(&item.release) {
            return Ok(Some(Fate::Coming));
        }
        if self.shelf.here(&item.release)? {
            return Ok(Some(Fate::Had));
        }
        // One whose list went bad on the disk is fetched again.
        if let Some(note) = coming::Note::open(&self.shelf.root, item.release)
            && let Ok((raw, list)) = note.list(&self.shelf.root)
        {
            return Ok(Some(Fate::Asleep(note, weight(&raw, &list))));
        }
        Ok(None)
    }

    fn fate(&self, line: &mut Line, item: &Item) -> R<Fate> {
        let (raw, list) = match chapter(line, item)? {
            Ok(both) => both,
            Err(odd) => return Ok(Fate::Unreadable(odd)),
        };
        let pages = same(list.files.iter().map(|p| p.print));
        if let Some(work) = self.shelf.by_another(&pages, list.by)? {
            self.shelf.set_twin(&item.release, &pages)?; // so they're asked for its pages too
            let note = work.release.and_then(|print| coming::Note::open(&self.shelf.root, print));
            let listed = note.map(|note| Fate::Asleep(note, weight(&raw, &list)));
            if let Some(fate) = listed.or(work.here().then_some(Fate::Had)) {
                return Ok(fate);
            }
        }
        Ok(if self.shelf.removed(&pages)? { Fate::Gone } else { Fate::New(raw, Box::new(list)) })
    }
}

#[test]
fn a_listed_chapter_needs_space_for_its_pages_and_the_finished_file() {
    let note = Note {
        release: Print::of(b"listed"),
        by: ferry_core::SecretKey::from_bytes([[1; 32]; 2]).public(),
        from: String::new(),
        title: "Listed".into(),
        series: None,
        turn: 1,
        asleep: true,
    };
    let chapter = Fate::Asleep(note, 100);
    let (need, biggest) = chapter.account(0, 0);
    assert!(!super::fits(need.saturating_add(biggest), 50, 200));
    assert_eq!(chapter.account(10, 10), (110, 100));
    assert_eq!(chapter.account(200, 200), (300, 200));
}
