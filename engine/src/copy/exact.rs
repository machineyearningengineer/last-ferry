//! Portable names don't grant access. An explicit route or a previously verified shelf supplies the bytes.
use super::{Copier, Done, Line, room, weight};
use crate::{
    R, answers,
    coming::{self, Note},
    known,
    portable::Portable,
    scan::{self, Look},
    shelf::same,
    theirs::{chapter, newest},
};
use ferry_core::{Print, PublicKey, format::Release, list, name};

#[derive(Clone, Copy)]
pub(crate) struct Exact {
    pub(crate) release: Print,
    author: PublicKey,
    page: Option<Print>,
}
impl Exact {
    pub(crate) fn from(link: Portable) -> Option<Self> {
        Some(Self { release: link.release?, author: link.key, page: link.page })
    }
    fn page_in(self, list: &Release) -> R<Option<usize>> {
        self.page
            .map(|print| {
                list.files
                    .iter()
                    .position(|f| f.print == print)
                    .map(|n| n + 1)
                    .ok_or_else(|| "That page isn't in this release".into())
            })
            .transpose()
    }
}

impl Copier<'_> {
    /// A complete local copy works even with no route or publisher left.
    pub(crate) fn local_exact(&self, target: Exact, done: &mut Done) -> R<bool> {
        if !self.shelf.here(&target.release)? {
            return Ok(false);
        }
        let Some(raw) = self.shelf.release(&target.release)? else { return Ok(false) };
        if Print::of(&raw) != target.release {
            return Err("The saved release has changed".into());
        }
        let list: Release = list::open(&raw, target.author)?;
        done.page = target.page_in(&list)?;
        done.name = name::clean(&list.title);
        done.had = 1;
        Ok(true)
    }
    pub(crate) fn exact(
        &self,
        from: &str,
        mut mirrors: impl Iterator<Item = String>,
        fallback: Option<&str>,
        target: Exact,
        done: &mut Done,
    ) -> R<()> {
        let mut source = from.to_owned();
        let (mut line, reached, now, title, items) = loop {
            let place = known::place(self.home, &source)?;
            let mut line = Line::new(place.clone());
            match line.wait_for_a_place(self.say, fallback.or(place.fallback.as_deref())) {
                Ok(reached) => {
                    done.fallback_used = source != from || place.host != reached.host;
                    let (now, title, items) = newest(&mut line, self.home, reached.by)?;
                    // The publisher can answer from a different shelf. Ask only for its signed list.
                    if !items.iter().any(|i| i.release == target.release && i.from == target.author)
                        && let Some(next) = mirrors.next()
                    {
                        source = next;
                        continue;
                    }
                    break (line, reached, now, title, items);
                }
                Err(e) if line.dial_failed => {
                    let Some(next) = mirrors.next() else {
                        return Err(e);
                    };
                    source = next;
                }
                Err(e) => return Err(e),
            }
        };
        let key = reached.by;
        let scope = now.1.shelf.map(|p| p.to_string()).unwrap_or_default();
        let release = target.release;
        let item = items
            .iter()
            .find(|i| i.release == release && i.from == target.author)
            .ok_or("This shelf doesn't list that release by that publisher")?;
        // An intermediary's signature covers its catalogue. Only the original author can sign this release.
        let (raw, list) = chapter(&mut line, item)?.map_err(|odd| odd.why)?;
        done.page = target.page_in(&list)?;
        done.name = name::clean(&title);
        scan::scan(self.shelf, Look::New, None)?;
        self.shelf.heard_from(&key.to_string(), &done.name, answers::now())?;
        known::remember(self.home, &reached, &now)?;
        self.shelf.lists(&key.to_string(), &scope, &items.iter().map(|i| i.release).collect::<Vec<_>>())?;
        if self.shelf.here(&release)? {
            done.had = 1;
            return Ok(());
        }
        if self.shelf.removed(&same(list.files.iter().map(|p| p.print)))? {
            done.gone = 1;
            return Ok(());
        }
        let waiting = coming::all(self.shelf)?;
        if let Some(note) = waiting.iter().find(|n| n.release == release) {
            note.asked_for(&self.shelf.root)?;
            done.coming = 1;
            return Ok(());
        }
        room(&self.shelf.root, weight(&raw, &list).saturating_mul(2), self.keep)?;
        if let Some(note) = coming::Note::open(&self.shelf.root, release)
            && note.list(&self.shelf.root).is_ok_and(|(old, _)| old == raw)
        {
            note.wake(self.shelf)?;
        } else {
            let note = Note {
                release,
                by: target.author,
                from: reached.link(),
                title: name::clean(&list.title),
                series: item.series.as_deref().map(name::clean),
                turn: waiting.last().map_or(1, |n| n.turn.saturating_add(1)),
                asleep: false,
            };
            self.save(&[(note, raw)])?;
        }
        done.queued = 1;
        Ok(())
    }
}
