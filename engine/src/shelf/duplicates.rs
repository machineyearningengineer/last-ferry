//! Review works with the same ordered pages, even across folders. This never picks a winner.
use super::{Shelf, path, quoted};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{hex, many, most},
};
use ferry_core::Print;
use rusqlite::params;
use serde_json::json;
use std::fmt::Write;

pub(crate) const DUPLICATES: Action = Action {
    name: "duplicates",
    says: "Review saved works with the same pages in the same order. This never merges or removes anything",
    needs: &[
        may("most", Kind::Number, "How many copies to list, up to 500. 50 unless you say otherwise"),
        may("skip", Kind::Number, "How many copies to skip. Use next to continue a group on another screen"),
    ],
    does: Does::Looks,
    run: duplicates,
};

fn duplicates(a: &Asked) -> R<Answer> {
    let skip = i64::try_from(a.number("skip").unwrap_or_default()).map_err(|_| "Too many copies to skip")?;
    review(&a.shelf()?, most(a), skip)
}

// Page by copy, since even a single group can be bigger than a screen. The index on same
// keeps copies together. A listed chapter without its own local copy doesn't count.
fn review(shelf: &Shelf, most: usize, skip: i64) -> R<Answer> {
    let sql = "select w.same, w.pages, w.place, s.place, w.title, w.label, w.maker, w.lang, w.revision, w.release
        from work w join series s on s.id = w.part
        where w.same is not null and w.away = 0 and w.pages > 0 and exists (
            select 1 from work other where other.same = w.same and other.id <> w.id
                and other.away = 0 and other.pages > 0)
        order by w.same, w.id limit ? offset ?";
    let mut rows = shelf.db.all(sql, params![most as i64 + 1, skip], |row| {
        let same = Print::from_bytes(row.get(0)?);
        let pages = row.get::<_, i64>(1)? as u64;
        let at = path(row, 2)?.display().to_string();
        let release = row.get::<_, Option<_>>(9)?.map(|p| Print::from_bytes(p).to_string());
        let copy = json!({
            "path": at, "series": hex(row.get_ref(3)?.as_blob()?), "title": row.get::<_, String>(4)?,
            "label": row.get::<_, String>(5)?, "maker": row.get::<_, String>(6)?, "lang": row.get::<_, String>(7)?,
            "revision": row.get::<_, u32>(8)?, "release": release,
        });
        Ok((same, pages, at, copy))
    })?;
    let next = (rows.len() > most).then(|| skip + most as i64);
    rows.truncate(most);
    let mut groups = vec![];
    let mut text = String::new();
    for group in rows.chunk_by(|a, b| a.0 == b.0) {
        let (same, pages, _, _) = &group[0];
        writeln!(text, "Identical pages ({}, {same})", many(*pages, "page"))?;
        for (_, _, at, _) in group {
            writeln!(text, "  {}", quoted(at))?;
        }
        let copies: Vec<_> = group.iter().map(|row| &row.3).collect();
        groups.push(json!({"same": same.to_string(), "pages": pages, "copies": copies}));
    }
    if let Some(next) = next {
        write!(text, "Continue with --skip {next}. A group can span several screens.")?;
    } else if groups.is_empty() {
        text = if skip == 0 { "No matching copies on this shelf" } else { "No more matching copies" }.into();
    }
    Ok(Answer::new(json!({"groups": groups, "next": next}), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::tests::{Temp, holds, stamp};
    use ferry_core::SecretKey;
    use std::path::Path;

    #[test]
    fn only_the_same_ordered_pages_count_even_across_series() -> R<()> {
        let home = Temp::new();
        let root = Path::new("/comics");
        let shelf = Shelf::open(&home.0, root)?;
        let change = shelf.begin()?;
        for (name, pages) in [
            ("Tide/1.cbz", &[1, 2][..]),
            ("Tide/1 - French.cbz", &[1, 3]),
            ("Other/1.cbz", &[2, 1]),
            ("Elsewhere/7.cbz", &[1, 2]),
            ("Tide/1 - Copy.cbz", &[1, 2]),
            ("Other/2.cbz", &[1, 2, 3]),
        ] {
            shelf.save(&root.join(name), stamp(1), &holds(pages))?;
        }
        for n in 100..200 {
            shelf.save(&root.join(format!("Unique/{n}.cbz")), stamp(1), &holds(&[n]))?;
        }
        change.commit()?;
        crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine")?;
        shelf.db.run("pragma query_only = on", [])?;
        let report = review(&shelf, 50, 0)?.data;
        let groups = report["groups"].as_array().ok_or("Expected a list")?;
        assert_eq!(groups.len(), 1);
        let copies = groups[0]["copies"].as_array().ok_or("Expected a list")?;
        assert_eq!(copies.len(), 3);
        assert_eq!(copies[0]["path"], "Tide/1.cbz");
        assert_eq!(copies[1]["path"], "Elsewhere/7.cbz");
        assert_eq!(copies[2]["path"], "Tide/1 - Copy.cbz");
        assert_ne!(copies[0]["series"], copies[1]["series"]);
        assert_eq!(copies[0]["series"], copies[2]["series"]);
        let first = review(&shelf, 2, 0)?.data;
        assert_eq!(first["next"], 2);
        assert_eq!(first["groups"][0]["copies"], json!(&copies[..2]));
        let tail = review(&shelf, 2, 2)?.data;
        assert_eq!(tail["groups"][0]["same"], groups[0]["same"]);
        assert_eq!(tail["groups"][0]["copies"], json!(&copies[2..]));
        assert!(tail["next"].is_null());
        shelf.db.run("pragma query_only = off", [])?;
        for copy in &copies[1..] {
            let at = copy["path"].as_str().ok_or("Expected a path")?;
            shelf.db.run("update work set away = 2 where place = ?", [at.as_bytes()])?;
        }
        assert_eq!(review(&shelf, 50, 0)?.data["groups"], json!([]));
        Ok(())
    }
}
