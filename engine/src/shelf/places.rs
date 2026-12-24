//! Where each of your devices is. Your place in a chapter is wherever you read last, on any of them. If another one was
//! somewhere else in it, you hear about that once, because you may have wanted that one.
use super::{Shelf, rows::Work, yours::Fact};
use crate::R;
use rusqlite::params;

/// Another place in the same chapter.
pub(crate) struct Elsewhere {
    pub(crate) name: String,
    pub(crate) page: u32,
    /// It was this device, before you read on with another one.
    pub(crate) here: bool,
}
impl Shelf {
    /// Says this device is on this page. One fact for each device, however much you read. Whatever the others were doing,
    /// you've seen it by now.
    pub(super) fn now_at(&self, same: &[u8], page: u32, at: i64) -> R<()> {
        let Some(me) = self.own("me")? else { return Ok(()) };
        let value = format!("{} {page}", self.hex(same)?);
        self.keep(&Fact { about: me.clone().into(), what: "now".into(), spot: 0, value, at })?;
        let sql = "insert or replace into own select 'met ' || cast(about as text), at from yours.fact where what = 'now' and about <> ?";
        self.db.run(sql, [me.as_bytes()]).map(drop)
    }
    /// Where your devices were in this work, if that isn't where you are. Nothing, once you've read on from there.
    pub(crate) fn elsewhere(&self, work: &Work) -> R<Vec<Elsewhere>> {
        let (Some(me), Some(page), false) = (self.own("me")?, work.at.page, work.at.done) else { return Ok(vec![]) };
        let sql = "select n.value, cast(substr(f.value, 66) as integer), f.about = ?2 from yours.fact f
            join yours.fact n on n.about = f.about and n.what = 'name' and n.value <> ''
            left join own on own.name = 'met ' || cast(f.about as text)
            where f.what = 'now' and substr(f.value, 1, 64) = (select lower(hex(same)) from work where id = ?1)
            and cast(substr(f.value, 66) as integer) between 1 and ?3 and cast(substr(f.value, 66) as integer) <> ?4
            and (f.about = ?2 or f.at > coalesce(own.value, 0)) order by f.at desc";
        self.db.all(sql, params![work.id, me.as_bytes(), work.pages as i64, page], |r| {
            Ok(Elsewhere { name: r.get(0)?, page: r.get(1)?, here: r.get(2)? })
        })
    }
    /// What the device at this link is called, if it's one of yours.
    pub(crate) fn device_at(&self, link: &str) -> R<Option<String>> {
        let sql = "select n.value from yours.fact f join yours.fact n on n.about = f.about and n.what = 'name'
            where f.what = 'ferry' and f.value = ? and n.value <> '' limit 1";
        self.db.one(sql, [link], |r| r.get(0))
    }
    fn hex(&self, same: &[u8]) -> R<String> {
        Ok(self.db.one("select lower(hex(?))", [same], |r| r.get(0))?.unwrap_or_default())
    }
}
