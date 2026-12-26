//! The signed list of each work, and the shelf that points at all of them.
use super::{
    Shelf,
    rows::{Found, WORK, Work, bytes},
    yours::same,
};
use crate::R;
use ferry_core::{Print, PublicKey, format};
use rusqlite::{Row, params};
use std::{collections::HashSet, path::Path};

/// One work on the signed shelf, and the series it's in.
pub(crate) struct Listed {
    pub(crate) item: format::Item,
    pub(crate) part: i64,
    pub(crate) chapter: Option<i64>,
    pub(crate) private: bool,
}
/// Two shelves can be signed: what people you invited see, and all of it, for your own devices. The second is only made once
/// something is private. This is what each thing about them is kept as.
pub(crate) fn named(all: bool, what: &str) -> String {
    format!("{}{what}", if all { "all " } else { "" })
}

impl Shelf {
    /// A few works that nobody has signed yet.
    pub(crate) fn unsigned(&self, most: usize) -> R<Vec<Work>> {
        self.db.all(&format!("{WORK} where \"by\" is null order by id limit ?"), [most as i64], Work::read)
    }
    /// The work in this file, if it can be signed before the rest of the folder is known: nobody else sees its series, and
    /// it isn't another try at something.
    pub(crate) fn early_in(&self, at: &Path) -> R<Option<Work>> {
        let sql = format!(
            "{WORK} where id = (select work from file where path = ?) and \"by\" is null and revision < 2
             and exists(select 1 from series where id = part and private = 1)"
        );
        self.db.one(&sql, [bytes(self.short(at))], Work::read)
    }
    /// The signed list for a work. With nothing in it, the work isn't shared.
    pub(crate) fn sign(
        &self,
        work: i64,
        pages: &[Found],
        by: PublicKey,
        was: Option<PublicKey>,
        raw: Option<&[u8]>,
    ) -> R<()> {
        self.recall(work, &same(pages.iter().map(|f| f.print)))?;
        let print = self.keep_release(raw)?;
        let sql = "update work set \"by\" = ?, release = ?, was = ? where id = ?";
        self.db
            .run(sql, params![by.to_string(), print, was.map_or(String::new(), |was| was.to_string()), work])
            .map(drop)
    }
    /// Everything that's here, for the signed shelf. The people you invited only hear about what isn't private.
    pub(crate) fn items(&self) -> R<Vec<Listed>> {
        let sql = "select \"by\", release, work.title, work.series, part, private or not checked, chapter from work cross join series on series.id = part
            where release is not null and away = 0 order by work.spot";
        let read =
            |r: &Row| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?));
        let item = |(by, print, title, series, part, private, chapter): (String, _, _, _, _, _, _)| {
            let from = PublicKey::read(&by)?;
            let item = format::Item {
                from,
                release: Print::from_bytes(print),
                title,
                series,
                label: None,
                date: None,
                docks: None,
            };
            Some(Listed { item, part, chapter, private })
        };
        Ok(self.db.all(sql, [], read)?.into_iter().filter_map(item).collect())
    }
    /// Puts away the parts of your own shelf, and drops the ones that aren't in it any more.
    pub(crate) fn keep_parts(&self, all: bool, parts: &[(Print, Vec<u8>)]) -> R<()> {
        let range = [named(all, "part "), named(all, "part!")];
        let sql = "select name from own where name > ? and name < ?";
        let mut old: HashSet<String> = self.db.all(sql, range, |r| r.get(0))?.into_iter().collect();
        for (print, raw) in parts {
            let name = named(all, &format!("part {print}"));
            if !old.remove(&name) {
                self.set(&name, std::str::from_utf8(raw)?)?;
            }
        }
        old.iter().try_for_each(|name| self.unset(name))
    }
    /// Your own shelf's list, or one of its parts.
    pub(crate) fn mine(&self, print: &Print, all: bool) -> R<Option<String>> {
        let print = print.to_string();
        if self.own(&named(all, "list"))?.as_ref() == Some(&print) {
            self.own(&named(all, "library"))
        } else {
            self.own(&named(all, &format!("part {print}")))
        }
    }
    /// Takes back the shelf that people you invited see, until it's signed again with a later number.
    pub(crate) fn unlist(&self) -> R<()> {
        ["newest", "library", "list"].iter().try_for_each(|name| self.unset(name))?;
        self.keep_parts(false, &[])
    }
}
