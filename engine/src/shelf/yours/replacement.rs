use super::*;
use crate::shelf::tests::{Temp, holds, stamp};
use ferry_core::SecretKey;
use std::path::Path;

fn publish(shelf: &Shelf) -> R<()> {
    crate::sign::publish(shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine")
}

#[test]
fn a_replacement_never_receives_the_previous_books_writes() -> R<()> {
    let mut accepted = vec![];
    for reuse in [false, true] {
        for action in ["read", "mark", "unread", "upto"] {
            let t = Temp::new();
            let reader = Shelf::open(&t.0, Path::new("/books"))?;
            let writer = reader.again(&t.0)?;
            let path = Path::new("/books/A/Chapter 1.cbz");
            writer.save(path, stamp(1), &holds(&[1, 2, 3]))?;
            publish(&writer)?;
            let old = reader.works(&[], 1)?.remove(0);
            let at = if reuse {
                writer.forget(path)?;
                Path::new("/books/B/Chapter 2.cbz")
            } else {
                path
            };
            writer.save(at, stamp(2), &holds(&[4, 5]))?;
            publish(&writer)?;
            let new = writer.works(&[], 1)?.remove(0);
            assert_eq!(old.id, new.id);
            assert_ne!(old.release, new.release);
            assert_ne!(old.same, new.same);
            if action == "unread" {
                writer.read_to(&new, 2, false)?;
            }
            let facts = writer.facts()?;
            let result = match action {
                "read" => reader.read_to(&old, 3, false).map(drop),
                "mark" => reader.mark(&old, 3, false),
                "unread" => reader.unread(&old).map(drop),
                _ => reader.read_up_to(old).map(drop),
            };
            drop((writer, reader));
            let reopened = Shelf::open(&t.0, Path::new("/books"))?;
            let current = reopened.works(&[], 1)?.remove(0);
            let marks = reopened.marks_in(&current)?;
            if result.is_ok() || reopened.facts()? != facts {
                accepted.push((reuse, action, current.at, marks));
            } else {
                assert_eq!(current.at.page, (action == "unread").then_some(2));
                assert!(marks.is_empty());
            }
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
    Ok(())
}

#[test]
fn unread_rolls_back_every_edition_if_the_second_fails() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/books"))?;
    for (name, page) in [("Ann", 1), ("Bob", 2)] {
        shelf.save(Path::new(&format!("/books/A/Chapter 1 [{name}].cbz")), stamp(1), &holds(&[page]))?;
    }
    publish(&shelf)?;
    let work = shelf.works(&[], 1)?.remove(0);
    let editions = shelf.editions(&work)?;
    assert_eq!(editions.len(), 2);
    for one in editions {
        shelf.read_to(&one, 1, false)?;
    }
    let facts = shelf.facts()?;
    shelf.db.run(
        "create temp trigger fail_second before update on yours.fact
        when new.what = 'place' and new.value = '' and exists
        (select 1 from fact where what = 'place' and value = '')
        begin select raise(abort, 'second edition'); end",
        [],
    )?;
    assert!(shelf.unread(&work).unwrap_err().to_string().contains("second edition"));
    let other = shelf.again(&t.0)?;
    assert_eq!(other.facts()?, facts);
    assert!(other.editions(&work)?.iter().all(|w| w.at.done));
    other.unread(&work)?;
    assert!(shelf.editions(&work)?.iter().all(|w| w.at == At::default()));
    Ok(())
}

#[test]
fn both_the_release_and_the_pages_must_still_match() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/books"))?;
    shelf.save(Path::new("/books/A.cbz"), stamp(1), &holds(&[1, 2]))?;
    publish(&shelf)?;
    let other = shelf.again(&t.0)?;
    let work = shelf.works(&[], 1)?.remove(0);
    let facts = shelf.facts()?;
    other.db.run("update work set release = null where id = ?", [work.id])?;
    assert!(shelf.mark(&work, 1, true).is_err(), "even a no-op must check the release");
    let unsigned = shelf.works(&[], 1)?.remove(0);
    other.db.run("update work set same = zeroblob(32) where id = ?", [work.id])?;
    assert!(shelf.read_to(&unsigned, 1, false).is_err());
    assert_eq!(other.facts()?, facts);
    Ok(())
}

#[test]
fn a_failed_upto_leaves_earlier_chapters_unread() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/books"))?;
    for n in 1..=2 {
        shelf.save(Path::new(&format!("/books/A/Chapter {n}.cbz")), stamp(1), &holds(&[n]))?;
    }
    publish(&shelf)?;
    let last = shelf.works(&[], 2)?.remove(1);
    let facts = shelf.facts()?;
    shelf.db.run(
        "create temp trigger fail_later before insert on yours.fact
        when new.what = 'place' and exists (select 1 from fact where what = 'place')
        begin select raise(abort, 'second chapter'); end",
        [],
    )?;
    let error = shelf.read_up_to(last).err().ok_or("expected a failure")?;
    assert!(error.to_string().contains("second chapter"));
    let other = shelf.again(&t.0)?;
    assert_eq!(other.facts()?, facts);
    assert!(other.works(&[], 2)?.iter().all(|w| w.at == At::default()));
    Ok(())
}
