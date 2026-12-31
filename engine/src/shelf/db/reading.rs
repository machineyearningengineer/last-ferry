//! Install these on existing shelves too. Changing schema.sql would force a full rescan.
use crate::R;
use rusqlite::{Connection, TransactionBehavior};

pub(super) fn upgrade(db: &mut Connection) -> R<()> {
    // What you chose for a series, copied from yours.db like the other choices.
    let paired = "select exists(select 1 from pragma_table_info('series') where name = 'pairs')";
    if !db.query_row(paired, [], |r| r.get::<_, bool>(0))? {
        db.execute("alter table series add column pairs text not null default ''", [])?;
    }
    db.execute("create index if not exists work_blurb on work(part, spot) where blurb <> ''", [])?;
    let installed = "select exists(select 1 from sqlite_schema where name = 'work_seen_out')";
    if db.query_row(installed, [], |r| r.get::<_, bool>(0))? {
        return Ok(());
    }
    let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !change.query_row(installed, [], |r| r.get::<_, bool>(0))? {
        change.execute_batch(
            "create trigger work_seen_out after delete on work when old.seen > 0 begin
                update series set seen = coalesce((select max(seen) from work where part = old.part), 0)
                where id = old.part and seen = old.seen;
             end;
             update series set seen = coalesce((select max(seen) from work where part = series.id), 0)
             where seen > 0 and seen > coalesce((select max(seen) from work where part = series.id), 0);",
        )?;
    }
    change.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::db::SCHEMA;

    #[test]
    fn upgrading_an_old_shelf_repairs_stale_seen_without_a_rescan() -> R<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(SCHEMA)?;
        db.execute("insert into series(place, spot, title, seen) values(x'01', x'01', 'Old', 123)", [])?;
        super::upgrade(&mut db)?;
        super::upgrade(&mut db)?;
        assert_eq!(db.query_row("select seen from series where title = 'Old'", [], |r| r.get::<_, i64>(0))?, 0);
        Ok(())
    }
}
