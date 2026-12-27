//! Private to this shelf and window. No fact, network request or action is created on restore.
use super::{FOUND, Found, Shelf, Stamp, Work, path};
use crate::R;
use ferry_continuation::{Anchor, Checkpoint, MAX_BYTES};
use ferry_core::Print;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request<'a> {
    op: String,
    window: u8,
    revision: Option<i64>,
    #[serde(borrow)]
    record: Option<&'a RawValue>,
    recipient: Option<Print>,
}
const STALE: &str = "This window changed. Reopen it before saving";

impl Shelf {
    fn available_here(&self, anchor: &Anchor, work: &Work) -> R<bool> {
        if !work.here() || work.release != Some(anchor.release) {
            return Ok(false);
        }
        let Some(page) = anchor.page().filter(|n| *n <= work.pages) else { return Ok(false) };
        let Some(list) = self.signed(work.id)? else { return Ok(false) };
        if list.files.iter().any(|f| f.whole.is_some()) {
            return Ok(false);
        }
        let Some(file) = list.files.get((page - 1) as usize).filter(|f| f.kind.picture().is_some()) else {
            return Ok(false);
        };
        let sql = format!("select file.path,file.size,file.changed,file.touched,file.inode,file.hurt,
          exists(select 1 from own where name = 'doubt ' || file.id),{FOUND}
          from file join page on page.file=file.id where file.work=? order by file.spot,file.id,page.spot limit 1 offset ?");
        let item = self.db.one(&sql, params![work.id, (page - 1) as i64], |r| {
            Ok((
                path(r, 0)?.to_owned(),
                Stamp::read(r, 1)?,
                r.get::<_, bool>(5)? || r.get::<_, bool>(6)?,
                Found::read(r, 7)?,
            ))
        })?;
        let Some((at, stamp, false, found)) = item else { return Ok(false) };
        if found.packed == 0 || found.print != file.print || found.bytes != file.bytes {
            return Ok(false);
        }
        let at = self.root.join(at);
        let Ok(meta) = at.symlink_metadata() else { return Ok(false) };
        if !meta.is_file() {
            return Ok(false);
        }
        let actual = Stamp::of(&meta);
        if stamp.changed != -1 {
            return Ok(actual == stamp);
        }
        // Recently scanned files can lack a reliable mtime. Verify only the requested page.
        if stamp.size != actual.size || stamp.inode != actual.inode || stamp.touched != actual.touched {
            return Ok(false);
        }
        if found.packed.max(found.bytes) > ferry_core::archive::PAGE {
            return Ok(false);
        }
        let Ok(input) = std::fs::File::open(at) else { return Ok(false) };
        let entry = ferry_core::archive::Entry {
            name: found.name,
            start: found.start,
            packed: found.packed,
            size: found.bytes,
            squeezed: found.squeezed,
            crc: 0,
        };
        Ok(entry.bytes(&crate::disk::Bytes(&input, meta.len())).is_ok_and(|bytes| Print::of(&bytes) == file.print))
    }

    // A missing file can still have its signed list in the index. Look only
    // within this chapter. More than one alternative needs a separate choice.
    fn other_page(&self, saved: &Checkpoint, work: &Work) -> R<Option<Anchor>> {
        let (Some(chapter), Some(old)) = (work.chapter, work.release) else { return Ok(None) };
        let sql = format!("{} where chapter = ? and id <> ? limit 2", super::rows::WORK);
        let others = self.db.all(&sql, params![chapter, work.id], Work::read)?;
        let [other] = others.as_slice() else { return Ok(None) };
        let Some(next) = other.release.filter(|_| other.here()) else { return Ok(None) };
        let (Some(original), Some(candidate)) = (self.release(&old)?, self.release(&next)?) else {
            return Ok(None);
        };
        let Some(page) = saved.alternative(&original, &candidate) else { return Ok(None) };
        Ok(self.available_here(&page, other)?.then_some(page))
    }

    pub(crate) fn window_state(&self, raw: &str) -> R<Value> {
        if raw.len() > MAX_BYTES + 256 {
            return Err("Window request too large".into());
        }
        if !raw.trim_start().starts_with('{') {
            return Err("Invalid window request".into());
        }
        let request: Request = serde_json::from_str(raw).map_err(|_| "Invalid window request")?;
        let Request { op, window, revision: expected, record, recipient } = request;
        if !(1..=32).contains(&window) {
            return Err("Invalid window".into());
        }
        let sql = "select revision,substr(record,1,?) from yours.checkpoint where shelf=? and window=?";
        let (revision, original) = self
            .db
            .one(sql, params![(MAX_BYTES + 1) as i64, self.folder(), window], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?))
            })?
            .unwrap_or_default();
        if revision < 0 || expected.is_some_and(|e| e != revision) {
            return Err(STALE.into());
        }
        // Decode before any mutation, including discard. An older app cannot overwrite a future record.
        let current = original.as_deref().map(Checkpoint::decode).transpose()?;
        let saving = expected.is_some();
        let view = match (op.as_str(), expected, record, recipient) {
            ("load", None, None, None) => current,
            ("save", Some(_), Some(record), None) => Some(Checkpoint::decode(record.get().as_bytes())?),
            ("discard", Some(_), None, None) => None,
            ("preview", Some(_), None, Some(recipient)) => {
                let preview = current.ok_or("No window to preview")?.project(recipient)?;
                return Ok(serde_json::from_slice(&preview)?);
            }
            _ => return Err("Invalid window request".into()),
        };
        let encoded = view.as_ref().map(Checkpoint::encode).transpose()?;
        let mut available = view.is_some();
        // Only the local view has a caption. Keep it out of saved bytes and recipient previews.
        let mut caption = String::new();
        let mut alternative = None;
        if let Some(v) = &view {
            for (index, anchor) in v.anchors().enumerate() {
                let Some(work) = self.work_of(&anchor.release)? else {
                    available = false;
                    continue;
                };
                available &= self.available_here(anchor, &work)?;
                if index == 0 {
                    if !saving && !available {
                        // Damage to an optional alternative must never hide the original window.
                        alternative = self.other_page(v, &work).ok().flatten();
                    }
                    caption = match work.series {
                        Some(series) if !work.label.is_empty() => format!("{series} · {}", work.label),
                        Some(series) => series,
                        None => work.title,
                    };
                }
            }
        }
        let mut next = revision;
        if saving && (original != encoded || revision == 0) {
            if revision >= (1 << 53) - 1 {
                return Err("Window revision exhausted".into());
            }
            next += 1;
            let changed = if revision == 0 {
                self.db.run(
                    "insert or ignore into yours.checkpoint(shelf,window,revision,record) values(?,?,?,?)",
                    params![self.folder(), window, next, encoded],
                )?
            } else {
                self.db.run(
                    "update yours.checkpoint set revision=?, previous=case when ? is null then null else record end,
                    record=? where shelf=? and window=? and revision=?",
                    params![next, encoded, encoded, self.folder(), window, revision],
                )?
            };
            if changed != 1 {
                return Err(STALE.into());
            }
        }
        let record: Option<Value> = encoded.as_deref().map(serde_json::from_slice).transpose()?;
        let mut result = json!({"revision":next,"record":record,"available":available,"caption":caption});
        if let Some(page) = alternative {
            result["alternative"] = serde_json::to_value(page)?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
