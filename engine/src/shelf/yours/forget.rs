//! Empty progress is a new fact, so syncing an older copy cannot undo the reset.
use super::{Shelf, WHEN, Work};
use crate::R;
use ferry_core::Print;
use std::{collections::BTreeSet, path::Path};

impl Shelf {
    /// As if you'd never opened it, whichever edition you read.
    pub(crate) fn unread(&self, work: &Work) -> R<super::At> {
        let change = self.begin_for(work)?;
        for other in self.editions(work)?.iter().filter(|w| w.id != work.id) {
            self.clear_progress(other)?;
        }
        let at = self.clear_progress(work)?;
        change.finish()?;
        Ok(at)
    }

    fn clear_progress(&self, work: &Work) -> R<super::At> {
        let same = work.same.as_deref().ok_or("Run `ferry look` first")?;
        // A restored place can carry a separate reading date. A bookmark has its own independent fact.
        let when = self.said_of(same, WHEN)?.map(|_| WHEN);
        self.does(work, ["place", "done"].into_iter().chain(when).map(|what| (what, String::new())))
    }

    /// The preview and the change see the same snapshot. An intervening read or edition change needs a new preview.
    pub(crate) fn forget_history(&self, home: &Path, confirm: Option<&str>) -> R<(usize, Print)> {
        let change = self.begin()?;
        let mut chapters = BTreeSet::new();
        let mut editions = Vec::new();
        let mut snapshot = b"ferry forget-history 1".to_vec();
        snapshot.extend(Print::of(home.as_os_str().as_encoded_bytes()).as_bytes());
        snapshot.extend(Print::of(self.root.as_os_str().as_encoded_bytes()).as_bytes());
        for work in self.begun()? {
            if !chapters.insert(work.chapter.unwrap_or(-work.id)) {
                continue;
            }
            let others = self.editions(&work)?;
            for edition in others.into_iter().filter(move |w| w.id != work.id).chain([work]) {
                let identity = edition.same.as_deref().ok_or("Run `ferry look` first")?;
                snapshot.extend(identity);
                serde_json::to_writer(
                    &mut snapshot,
                    &(edition.chapter, edition.at.page, edition.at.done, edition.seen),
                )?;
                editions.push(edition);
            }
        }
        let token = Print::of(&snapshot);
        if let Some(given) = confirm {
            if Print::read(given) != Some(token) {
                return Err(
                    "That confirmation doesn't match this shelf's progress. Preview again without --confirm".into()
                );
            }
            let mut cleared = BTreeSet::new();
            for work in &editions {
                let same = work.same.as_deref().ok_or("Run `ferry look` first")?;
                self.clear_progress(work)?;
                cleared.insert(Print::from_bytes(same.try_into()?));
            }
            self.forget_stats_now()?;
            // A device's last open page is a separate hint. Never clear its place in a different book.
            let devices = self.devices()?.into_iter().map(|(id, _)| id).chain(self.own("me")?);
            for device in devices {
                let id = device.as_bytes();
                if let Some(now) = self.said_of(id, "now")?
                    && let Some((same, _)) = now.split_once(' ')
                    && Print::read(same).is_some_and(|print| cleared.contains(&print))
                {
                    self.say(id, "now", "")?;
                }
            }
        }
        change.finish()?;
        Ok((chapters.len(), token))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::tests::{Temp, holds, stamp};

    #[test]
    fn a_failed_reset_keeps_every_edition_and_a_completed_one_outlasts_old_sync() {
        let temp = Temp::new();
        let shelf = Shelf::open(&temp.0, Path::new("/comics")).unwrap();
        let change = shelf.begin().unwrap();
        for (n, name) in ["Chapter 1", "Chapter 1 v2", "Chapter 2"].into_iter().enumerate() {
            let path = format!("/comics/Low Tide/{name}.cbz");
            shelf.save(Path::new(&path), stamp(n as i64), &holds(&[n as u32, 9])).unwrap();
        }
        change.commit().unwrap();
        crate::sign::publish(&shelf, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
        shelf.set("me", "here").unwrap();
        for work in shelf.works(&[], 9).unwrap() {
            shelf.read_to(&work, 1, false).unwrap();
        }
        let old = shelf.facts().unwrap();
        assert_eq!(shelf.begun().unwrap().len(), 3);
        let (count, token) = shelf.forget_history(&temp.0, None).unwrap();
        assert_eq!(count, 2);
        let code = token.to_string();
        assert!(shelf.forget_history(Path::new("/other-profile"), Some(&code)).is_err());
        shelf
            .db
            .run(
                "create temp trigger fail_last before update of page on work
            when new.title = 'Chapter 2' and new.page is null begin select raise(abort, 'failure'); end",
                [],
            )
            .unwrap();
        assert!(shelf.forget_history(&temp.0, Some(&code)).is_err());
        assert_eq!(shelf.facts().unwrap(), old);
        assert_eq!(shelf.begun().unwrap().len(), 3);
        shelf.db.run("drop trigger fail_last", []).unwrap();
        shelf.forget_history(&temp.0, Some(&code)).unwrap();
        shelf.hear(&old).unwrap();
        assert!(shelf.begun().unwrap().is_empty());
        assert_eq!(shelf.said_of(b"here", "now").unwrap(), None);
        assert_eq!(shelf.forget_history(&temp.0, None).unwrap().0, 0);
    }
}
