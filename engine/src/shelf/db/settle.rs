//! What's been forgotten is still in the log until that's written back and emptied, and that can't be done while another
//! program is reading. So it's owed from the same change that forgets, and tried again until it's done.
use super::Db;
use crate::R;
use std::{cell::Cell, time::Duration};

thread_local! {
    static PATIENCE: Cell<Duration> = const { Cell::new(Duration::from_secs(5)) };
}
/// How long to wait here for somebody else to be done with the files.
pub(super) fn patience() -> Duration {
    PATIENCE.get()
}
/// SQLite asks on the thread that's waiting, so this holds for what `run` does and nothing else.
pub(in crate::shelf) fn waiting<T>(limit: Duration, run: impl FnOnce() -> T) -> T {
    struct Back(Duration);
    impl Drop for Back {
        fn drop(&mut self) {
            PATIENCE.set(self.0);
        }
    }
    let _back = Back(PATIENCE.replace(limit));
    run()
}

/// Somebody pressed a button, so it's worth a moment.
pub(in crate::shelf) const ASKED: Duration = Duration::from_secs(1);
/// Nobody's waiting for it, so it's only tried.
pub(in crate::shelf) const PASSING: Duration = Duration::from_millis(20);

impl Db {
    /// Goes in the same change as the forgetting. Each has a mark of its own, so nobody takes away one that came later.
    pub(in crate::shelf) fn owe(&self) -> R<()> {
        let sql = "insert or replace into yours.choice values('', 'forgotten', hex(randomblob(16)))";
        self.run(sql, []).map(drop)
    }
    pub(in crate::shelf) fn owed(&self) -> R<Option<String>> {
        let sql = "select value from yours.choice where shelf = '' and name = 'forgotten'";
        self.one(sql, [], |r| r.get(0))
    }
    /// Whether nothing that was forgotten is left in the files.
    pub(in crate::shelf) fn settle(&self, limit: Duration) -> bool {
        let empty = || -> R<bool> {
            let Some(mark) = self.owed()? else { return Ok(true) };
            let busy = self.it()?.query_row("pragma yours.wal_checkpoint(truncate)", [], |r| r.get::<_, i64>(0))?;
            if busy == 0 {
                self.run("delete from yours.choice where shelf = '' and name = 'forgotten' and value = ?", [mark])?;
            }
            Ok(busy == 0)
        };
        waiting(limit, empty).unwrap_or(false)
    }
}
