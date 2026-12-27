//! What has to do with one version of a chapter: the others, in every folder of the shelf.
use super::Shelf;
use crate::R;
use std::collections::BTreeSet;

impl Shelf {
    /// The chapters this is in that have something else in them too.
    fn chapters_of(&self, same: &[u8]) -> R<Vec<i64>> {
        let sql = "select distinct chapter from work w where same = ? and chapter is not null
            and exists (select 1 from work o where o.chapter = w.chapter and o.id <> w.id)";
        self.db.all(sql, [same], |r| r.get(0))
    }
    /// The versions of this in each chapter it's in, the oldest first. Only itself, if there are no others.
    fn lines(&self, same: &[u8]) -> R<Vec<Vec<Vec<u8>>>> {
        let mut all = vec![vec![same.to_vec()]];
        for chapter in self.chapters_of(same)? {
            let lines = self.versions(&self.every(chapter)?)?.into_iter();
            let lines = lines.map(|line| line.0.into_iter().map(|v| v.same).collect::<Vec<_>>());
            all.extend(lines.filter(|line| line.iter().any(|one| one == same)));
        }
        Ok(all)
    }
    /// The oldest version in each of those. Two versions of one thing always share one.
    pub(in crate::shelf) fn lines_of(&self, same: &[u8]) -> R<BTreeSet<Vec<u8>>> {
        Ok(self.lines(same)?.into_iter().filter_map(|line| line.into_iter().next()).collect())
    }
    pub(in crate::shelf) fn in_line(&self, same: &[u8]) -> R<BTreeSet<Vec<u8>>> {
        Ok(self.lines(same)?.into_iter().flatten().collect())
    }
    /// Follow a bookmark into later editions using the same page correspondence as carry.
    pub(in crate::shelf) fn later_pages(&self, same: &[u8], spot: i64) -> R<BTreeSet<(Vec<u8>, i64)>> {
        let mut pages = BTreeSet::new();
        for chapter in self.chapters_of(same)? {
            for line in self.versions(&self.every(chapter)?)? {
                let Some(from) = line.0.iter().find(|v| v.same == same) else { continue };
                let old = from.pages();
                for to in line.0.iter().filter(|v| v.turn() > from.turn()) {
                    if let Some(page) = super::to_page(&super::moved(&old, &to.pages()), spot) {
                        pages.insert((to.same.clone(), page));
                    }
                }
            }
        }
        Ok(pages)
    }
    /// Brings everything along that has to do with these, in every folder of the shelf, until there's nothing left to bring.
    pub(in crate::shelf) fn level(&self, mut about: BTreeSet<Vec<u8>>) -> R<()> {
        let (mut on, mut look) = (BTreeSet::new(), about.clone());
        while let Some(same) = look.pop_first() {
            for chapter in self.chapters_of(&same)? {
                if on.insert(chapter) {
                    let new =
                        self.every(chapter)?.into_iter().filter_map(|w| w.same).filter(|s| about.insert(s.clone()));
                    look.extend(new);
                }
            }
        }
        let (mut was, mut now) = (vec![], self.facts()?);
        while now != was {
            on.iter().try_for_each(|chapter| self.bring_in(*chapter))?;
            was = std::mem::replace(&mut now, self.facts()?);
        }
        Ok(())
    }
}
