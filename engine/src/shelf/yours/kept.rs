//! Which chapters you kept something in, for writing all of it down somewhere else.
//!
//! What you kept outlives the chapter's file, but a chapter that's gone has no name. So `kept-in` says which series it was in and
//! what it was called. It's said once, by whichever device first writes it down, so two that call it something else don't
//! take turns.
use super::{R, Row, Shelf, Work, marks::STAR, notes::Note, params};
use std::collections::BTreeSet;

const IN: &str = "kept-in";

/// A chapter that isn't on this shelf, and what you kept in it.
pub(crate) struct Adrift {
    pub(crate) about: Vec<u8>,
    /// What `name_kept` said about it.
    pub(crate) named: Option<String>,
    /// The page, and when. 0 is the whole chapter.
    pub(crate) stars: Vec<(u32, i64)>,
    pub(crate) notes: Vec<Note>,
}

impl Shelf {
    /// Everything you kept in chapters that aren't here.
    pub(crate) fn adrift(&self) -> R<Vec<Adrift>> {
        let mut every = BTreeSet::new();
        for what in ["what = 'jot'", "what in ('mark', 'star')"] {
            let sql = format!("select about from yours.fact where {what} and value <> '' and at < ?");
            every.extend(self.db.all(&sql, [i64::MAX], |r| r.get::<_, Vec<u8>>(0))?);
        }
        let mut out = vec![];
        for about in every {
            if self.db.one("select 1 from work where same = ? limit 1", [&about], |_| Ok(()))?.is_some() {
                continue;
            }
            let sql =
                "select what, spot, at from yours.fact where about = ? and what in ('mark', 'star') and value <> ''";
            let read = |r: &Row| Ok((if r.get::<_, String>(0)? == STAR { 0 } else { r.get(1)? }, r.get(2)?));
            let stars = self.db.all(sql, [&about], read)?;
            out.push(Adrift { named: self.said_of(&about, IN)?, stars, notes: self.jots_about(&about)?, about });
        }
        Ok(out)
    }
    /// Says where chapters are, for when they aren't here any more.
    pub(crate) fn name_kept<'a>(&self, all: impl Iterator<Item = (&'a Work, &'a str)>) -> R<()> {
        let change = self.begin()?;
        for (work, name) in all {
            if let Some(same) = &work.same
                && self
                    .db
                    .one(
                        "select 1 from yours.fact where about = ? and what = ? and spot = 0",
                        params![same, IN],
                        |_| Ok(()),
                    )?
                    .is_none()
            {
                self.say(same, IN, name.get(..name.floor_char_boundary(500)).unwrap_or_default())?;
            }
        }
        change.finish()
    }
    /// The same number for the same chapter on every device.
    pub(crate) fn number_of(work: &Work) -> &[u8] {
        work.same.as_deref().unwrap_or_default()
    }
}
