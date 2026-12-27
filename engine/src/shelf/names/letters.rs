//! Reuse the existing search index. Original pieces are hex, so a token starting with r can never match one.
use super::{Fit, fit, hex, pieces};
use crate::{R, find::latin};
use rusqlite::{Connection, TransactionBehavior, params};

/// Hex keeps SQLite from applying its own language rules to the index.
pub(super) fn tokens(folded: &str, roman: Option<&str>) -> String {
    let original = pieces(folded).into_iter().map(|p| hex(p.as_bytes()));
    let extra = roman.into_iter().flat_map(pieces).map(|p| format!("r{}", hex(p.as_bytes())));
    original.chain(extra).collect::<Vec<_>>().join(" ")
}

/// Avoid adding reading guesses for a number or a single initial.
pub(super) fn eligible(asked: &str) -> bool {
    asked.is_ascii() && asked.bytes().filter(u8::is_ascii_alphabetic).take(2).count() == 2
}

pub(super) fn matches(asked: &str, shown: &str) -> Option<Fit> {
    if !eligible(asked) {
        return None;
    }
    Some(Fit::Latin(match fit(asked, &latin(shown)?)? {
        Fit::Whole => 4,
        Fit::Begins => 3,
        Fit::Words => 2,
        _ => 1,
    }))
}

// Changing schema.sql would discard an entire shelf index. Instead, queue only names that might need new
// pieces, including any added when the reader goes back to an older Ferry. Original files are never read.
pub(in crate::shelf) fn upgrade(db: &mut Connection) -> R<()> {
    let present = "select exists(select 1 from sqlite_schema where name = 'to_spell')";
    if !db.query_row(present, [], |r| r.get::<_, bool>(0))? {
        let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Another opener may have finished between the cheap read and the writer lock.
        if !change.query_row(present, [], |r| r.get::<_, bool>(0))? {
            change.execute_batch(
                "create table to_spell(id integer primary key references name on delete cascade);
             create trigger spell_name after insert on name when length(cast(new.folded as blob)) <> length(new.folded)
             begin insert into to_spell values(new.id); end;
             insert into to_spell select id from name where length(cast(folded as blob)) <> length(folded);",
            )?;
        }
        change.commit()?;
    }
    while db.query_row("select exists(select 1 from to_spell)", [], |r| r.get::<_, bool>(0))? {
        let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        {
            let mut page = change
                .prepare("select id, folded, coalesce(shown, '') from to_spell left join name using(id) limit 256")?;
            let mut replace = change.prepare("insert or replace into piece(rowid, text) values(?, ?)")?;
            let mut rows = page.query([])?;
            let mut ids = Vec::new();
            while let Some(row) = rows.next()? {
                let id = row.get::<_, i64>(0)?;
                if let Some(other) = latin(row.get_ref(2)?.as_str()?) {
                    replace.execute(params![id, tokens(row.get_ref(1)?.as_str()?, Some(&other))])?;
                }
                ids.push(id);
            }
            let mut done = change.prepare("delete from to_spell where id = ?")?;
            for id in ids {
                done.execute([id])?;
            }
        }
        change.commit()?;
    }
    Ok(())
}
