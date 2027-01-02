//! Somebody can press Start while the clock is wrong, and put it right later.
use crate::{R, shelf::Shelf};

impl Shelf {
    /// A day that hasn't come yet becomes today, or nothing would count until it does. Tomorrow is fine: it's already that day
    /// over the date line.
    pub(super) fn right_the_days(&self) -> R<()> {
        let wrong = "shelf = ? and max(began, coalesce(ended, '')) > date('now', 'localtime', '+1 day')";
        let sql = format!("select 1 from yours.counting where {wrong} limit 1");
        if self.db.one(&sql, [self.folder()], |_| Ok(()))?.is_some() {
            let sql = format!(
                "update yours.counting set began = min(began, date('now', 'localtime')),
                ended = min(ended, date('now', 'localtime')) where {wrong}"
            );
            self.db.run(&sql, [self.folder()])?;
        }
        Ok(())
    }
}
