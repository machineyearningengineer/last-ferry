//! A reading position must advance past its own reset, never past another chapter's clock.
use super::{R, Shelf, params};

impl Shelf {
    /// The local sequence keeps rapid reads and bookmark pages ordered, including within a millisecond.
    /// It never includes a received timestamp. Discard its lead after a large local clock correction.
    pub(in crate::shelf) fn reading_tick(&self, about: &[u8], what: &str, spot: i64) -> R<i64> {
        // Undo and publisher corrections compare reads across editions of the same chapter.
        let sql = "insert into own(name,value) values('reading clock',cast(unixepoch('subsec') * 1000 as integer))
            on conflict(name) do update set value = case
                when value between excluded.value and excluded.value + 60000 then value + 1 else excluded.value end
            returning max(value, coalesce((select at + 1 from yours.fact
                where about = ?1 and what = ?2 and spot = ?3), 0),
                case when ?2 = 'place' then coalesce((select max(at) + 1 from yours.fact
                    where about = ?1 and what in ('done','when','fixed') and spot = 0), 0) else 0 end,
                case when ?2 = 'place' then coalesce((select max(f.at) + 1 from work w
                    cross join work other on other.chapter = w.chapter and other.same <> ?1
                    cross join yours.fact f on f.about = other.same
                    where w.same = ?1 and f.what in ('place','done','when','fixed') and f.spot = 0), 0) else 0 end)";
        let at = self.db.one(sql, params![about, what, spot], |r| r.get::<_, i64>(0))?.ok_or("No reading clock")?;
        if at >= 1 << 53 {
            return Err("The date of this edit is too far ahead".into());
        }
        Ok(at)
    }
}
