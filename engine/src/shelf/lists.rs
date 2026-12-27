//! Keep the exact signed bytes off the rows we read when browsing a shelf.
use super::{Shelf, bytes};
use crate::R;
use ferry_core::{Print, format::Release, list::List};
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use rusqlite::{Params, params};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::path::Path;

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    key: &'a RawValue,
}

/// Borrow the token including quotes and escapes. Serializing even just the key could change the print.
fn split(raw: &[u8]) -> (usize, &[u8], Vec<u8>) {
    let Ok(envelope) = serde_json::from_slice::<Envelope>(raw) else { return (0, &[], raw.to_vec()) };
    let key = envelope.key.get().as_bytes();
    let Some(range) = raw.subslice_range(key) else { return (0, &[], raw.to_vec()) };
    (range.start, key, [&raw[..range.start], &raw[range.end..]].concat())
}

impl Shelf {
    pub(super) fn keep_release(&self, raw: Option<&[u8]>) -> R<Option<[u8; 32]>> {
        let Some(raw) = raw else { return Ok(None) };
        let print = *Print::of(raw).as_bytes();
        let (at, key, rest) = split(raw);
        self.db.run("insert into publisher(token) values(?) on conflict do nothing", [key])?;
        let sql = "insert into signed(print, publisher, at, packed) select ?, id, ?, ? from publisher where token = ?
            on conflict do nothing";
        self.db.run(sql, params![print, at as i64, compress_to_vec(&rest, 1), key])?;
        Ok(Some(print))
    }

    pub(super) fn list_bytes(&self, query: &str, with: impl Params) -> R<Option<Vec<u8>>> {
        let sql = format!(
            "select print, at, token, packed from signed join publisher on publisher.id = signed.publisher
            where print = ({query})"
        );
        let row = self.db.one(&sql, with, |r| {
            Ok((r.get(0)?, r.get::<_, u32>(1)? as usize, r.get::<_, Vec<u8>>(2)?, r.get::<_, Vec<u8>>(3)?))
        })?;
        let Some((print, at, key, packed)) = row else { return Ok(None) };
        let bad = "a signed list in the index is damaged";
        let limit = (Release::MOST as usize).checked_sub(key.len()).ok_or(bad)?;
        let mut raw = decompress_to_vec_with_limit(&packed, limit).map_err(|_| bad)?;
        if at > raw.len() {
            return Err(bad.into());
        }
        raw.splice(at..at, key);
        if Print::of(&raw) != Print::from_bytes(print) {
            return Err(bad.into());
        }
        Ok(Some(raw))
    }

    pub(crate) fn release(&self, print: &Print) -> R<Option<Vec<u8>>> {
        self.list_bytes("?", [print.as_bytes()])
    }
    /// The publisher's own seal, if this file came with one.
    pub(crate) fn seal_in(&self, at: &Path) -> R<Option<Vec<u8>>> {
        let sql = "select release from work join file on file.work = work.id where path = ? and sealed = 1";
        self.list_bytes(sql, [bytes(self.short(at))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::{
        Sealed,
        tests::{Temp, holds, stamp},
    };
    use ferry_core::{SecretKey, list};

    #[test]
    fn every_copy_keeps_its_exact_signed_bytes() -> R<()> {
        let home = Temp::new();
        let open = || Shelf::open(&home.0, Path::new("/comics"));
        let shelf = open()?;
        let key = SecretKey::from_bytes([[7; 32]; 2]);
        let mut file = holds(&[1, 2, 3]);
        let list = Release {
            by: key.public(),
            title: "Low Tide".into(),
            number: 1,
            replaces: None,
            note: None,
            was: None,
            docks: vec![],
            files: file.pages.iter().map(|f| f.page()).collect(),
            about: None,
        };
        let raw = list::seal(&list, &key)?;
        let mut spaced = raw.clone();
        spaced.insert(0, b' ');
        let (at, token, _) = split(&raw);
        let mut escaped = raw.clone();
        escaped.splice(at + 1..at + 2, format!("\\u{:04x}", token[1]).bytes());
        let paths = ["a.cbz", "b.cbz", "c.cbz", "d.cbz"].map(|name| shelf.root.join(name));
        let all = [&raw, &raw, &spaced, &escaped];
        for (path, bytes) in paths.iter().zip(all) {
            let list = list::open::<Release>(bytes, key.public())?;
            file.sealed = Some(Sealed { raw: bytes.clone(), list });
            shelf.save(path, stamp(1), &file)?;
        }
        drop(shelf);
        let shelf = open()?;
        let counts = || {
            let sql = "select (select count(*) from signed), (select count(*) from publisher)";
            shelf.db.one(sql, [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
        };
        assert_eq!(counts()?, Some((3, 2)));
        for (path, bytes) in paths.iter().zip(all) {
            assert_eq!(shelf.seal_in(path)?.as_ref(), Some(bytes));
            assert_eq!(shelf.release(&Print::of(bytes))?.as_ref(), Some(bytes));
            shelf.forget(path)?;
        }
        assert_eq!(counts()?, Some((0, 0)));
        Ok(())
    }

    #[test]
    fn damaged_lists_are_never_served() -> R<()> {
        let home = Temp::new();
        let shelf = Shelf::open(&home.0, Path::new("/comics"))?;
        let raw = br#"{"key":"abc"}"#;
        shelf.keep_release(Some(raw))?;
        shelf.db.run("update publisher set token = ?", [b"xyz"])?;
        assert!(shelf.release(&Print::of(raw)).is_err());
        shelf.db.run("update signed set at = 999", [])?;
        assert!(shelf.release(&Print::of(raw)).is_err());
        Ok(())
    }
}
