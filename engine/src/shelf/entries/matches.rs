//! A source or language may appear on only one side of a list import.
//! These names are suggestions only. They never become aliases or decide which entry owns a series.
use super::{BTreeSet, Entry, R, Shelf, fold};

fn without_label(title: &str) -> Option<String> {
    let (base, label) = title
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .or_else(|| title.strip_suffix(']').and_then(|s| s.rsplit_once(" [")))?;
    let source = matches!(label.trim().to_ascii_lowercase().as_str(), "komga" | "kavita" | "suwayomi");
    let base = fold(base);
    (!base.is_empty() && (source || crate::chapter::tongue(label).is_some())).then_some(base)
}

impl Shelf {
    pub(super) fn names_for(&self, entry: &Entry) -> R<BTreeSet<i64>> {
        let title = entry.told("title");
        let name = fold(title);
        let sql = "select part from name where folded = ? and kind in (0, 2)";
        let mut found: BTreeSet<i64> = self.db.all(sql, [&name], |r| r.get(0))?.into_iter().collect();
        if !found.is_empty() || name.is_empty() || !matches!(entry.told("entry"), "comic" | "book") {
            return Ok(found);
        }
        if let Some(base) = without_label(title) {
            found.extend(self.db.all(sql, [base], |r| r.get::<_, i64>(0))?);
        } else {
            // The folded suffix begins with a space. Bound this index range for very common prefixes.
            // If we can't see the whole range we can't rule out a second match.
            let sql = "select part, shown from name where kind in (0, 2) and folded >= ? and folded < ? limit 65";
            let rows: Vec<(i64, String)> =
                self.db.all(sql, [format!("{name} "), format!("{name}!")], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if rows.len() <= 64 {
                for (id, shown) in rows {
                    if without_label(&shown).as_ref() == Some(&name) {
                        found.insert(id);
                    }
                }
            }
        }
        if found.len() != 1 {
            found.clear();
        }
        Ok(found)
    }
}
