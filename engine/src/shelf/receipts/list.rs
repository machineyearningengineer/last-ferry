//! A shelf's local receipts, including ones from before start times were recorded.
use super::{R, Receipt, Shelf, params};

impl Shelf {
    pub(super) fn next_start(&self) -> R<i64> {
        // Set up only on approval. No change to the table used by older writers.
        self.db.index_mihon_receipts()?;
        let sql = "select max(cast(unixepoch('subsec') * 1000 as integer),
                   coalesce((select json_extract(receipt,'$.started') + 1 from yours.mihon_job
                   where shelf = ? order by json_extract(receipt,'$.started') desc, operation limit 1), 0))";
        self.db.one(sql, [self.folder()], |r| r.get(0))?.ok_or_else(|| "Check the import date".into())
    }

    pub(crate) fn history_jobs(&self, from: u64, count: usize) -> R<Vec<(String, String, Receipt)>> {
        let exists = |name: &str| self.db.one("select 1 from yours.sqlite_schema where name = ?", [name], |_| Ok(()));
        if exists("mihon_job")?.is_none() {
            return Ok(vec![]);
        }
        // Until an approval creates the index, all times are unknown. Keep a stable order by operation.
        let order = if exists("mihon_recent")?.is_some() {
            "json_extract(receipt,'$.started') desc, operation"
        } else {
            "operation"
        };
        let sql = format!(
            "select operation, coalesce(strftime('%Y-%m-%d %H:%M UTC',
            json_extract(receipt,'$.started') / 1000, 'unixepoch'), ''), receipt from yours.mihon_job
            where shelf = ? and operation > '' and (expires is null or expires > unixepoch())
            order by {order} limit ? offset ?"
        );
        let offset = i64::try_from(from).unwrap_or(i64::MAX);
        self.db
            .all(&sql, params![self.folder(), count as i64, offset], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))
            })?
            .into_iter()
            .map(|(id, started, raw)| Ok((id, started, serde_json::from_str(&raw)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::tests::Temp;
    use std::path::Path;

    #[test]
    fn older_receipts_stay_visible_on_their_own_shelf_without_inventing_a_date() -> R<()> {
        let temp = Temp::new();
        let shelf = Shelf::open(&temp.0, Path::new("/comics"))?;
        let change = shelf.begin()?;
        shelf.db.run(
            "create table yours.mihon_job(operation text primary key, shelf text not null,
            receipt text not null, expires integer, unique(expires,operation)) without rowid",
            [],
        )?;
        let raw =
            r#"{"state":"partial","total":3,"committed":1,"skipped":0,"undone":0,"conflicts":0,"snapshot":"private"}"#;
        let sql = "insert into yours.mihon_job values(?,?,?,null)";
        shelf.db.run(sql, ["old", shelf.folder(), raw])?;
        shelf.db.run(sql, ["other", "/different", raw])?;
        let old = shelf.history_jobs(0, 5)?;
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].0, "old");
        assert_eq!(old[0].1, "");
        assert_eq!(old[0].2.committed, 1);
        shelf.start_history("new", &[], 0, shelf.history_snapshot()?)?;
        // An older writer can still add a receipt after the new index appears.
        shelf.db.run(sql, ["earlier", shelf.folder(), raw])?;
        let all = shelf.history_jobs(0, 5)?;
        assert_eq!(all.iter().map(|j| j.0.as_str()).collect::<Vec<_>>(), ["new", "earlier", "old"]);
        assert!(all[0].1.ends_with(" UTC"));
        assert!(all[1].1.is_empty());
        assert!(shelf.history_jobs(u64::MAX, 5)?.is_empty());
        change.finish()
    }
}
