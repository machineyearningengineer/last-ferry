//! A timestamp alone loses bookmarks made on different devices in the same millisecond.
use super::{Mark, R, Row, Shelf, WORK, Work, params};
use crate::answers::{hex, unhex};

fn cursor(text: &str) -> R<(i64, Vec<u8>, u32)> {
    let wrong = "Use the `next` from the previous list of bookmarks";
    let Some((at, rest)) = text.split_once(':') else {
        // Old cursors meant strictly before this millisecond. A nonempty chapter sorts after the empty blob.
        let at = text.parse::<u64>().map_err(|_| wrong)?;
        return Ok((i64::try_from(at).unwrap_or(i64::MAX), vec![], 0));
    };
    let (same, page) = rest.split_once(':').ok_or(wrong)?;
    let about = unhex(same).filter(|b| b.len() == 32).ok_or(wrong)?;
    Ok((at.parse().map_err(|_| wrong)?, about, page.parse().map_err(|_| wrong)?))
}

impl Shelf {
    /// Everything you marked, the latest first. One that isn't on this shelf any more is kept, but not shown.
    pub(crate) fn marks(&self, before: impl ToString, most: usize) -> R<Vec<Mark>> {
        let sql = "select about, spot, at from yours.fact where what = 'mark' and value <> '' and (at, about, spot) < (?, ?, ?)
            order by at desc, about desc, spot desc limit ?";
        let read = |r: &Row| Ok((r.get::<_, Vec<u8>>(0)?, r.get(1)?, r.get(2)?));
        let mut out = vec![];
        let (mut at, mut about, mut spot) = cursor(&before.to_string())?;
        if most == 0 {
            return Ok(out);
        }
        loop {
            let some = self.db.all(sql, params![at, about, spot, most as i64], read)?;
            for (same, page, seen) in &some {
                at = *seen;
                about.clone_from(same);
                spot = *page;
                let work = self.db.one(&format!("{WORK} where same = ? limit 1"), [same], Work::read)?;
                // The same mark is on every version of a chapter, and it's shown once.
                let Some((work, page)) = work.map(|w| self.marked(w, *page, *seen)).transpose()?.flatten() else {
                    continue;
                };
                let found = self.pages_of(work.id)?;
                if let Some(f) = usize::try_from(page).ok().and_then(|n: usize| found.get(n.checked_sub(1)?))
                    // A carried mark has its own fact on the newer edition. Only that row owns the cursor.
                    && work.same.as_ref() == Some(same)
                {
                    out.push(Mark { print: f.print, work, page, cursor: format!("{}:{}:{}", at, hex(same), spot) });
                }
                if out.len() == most {
                    return Ok(out);
                }
            }
            if some.len() < most {
                return Ok(out);
            }
        }
    }
}
