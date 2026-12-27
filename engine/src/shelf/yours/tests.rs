use super::*;
use crate::shelf::tests::{Temp, holds, stamp};
use ferry_core::SecretKey;
use std::path::Path;

mod lists;

#[test]
fn a_made_up_time_of_reading_does_not_count() {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics")).unwrap();
    shelf.save(Path::new("/comics/Low Tide/Chapter 1.cbz"), stamp(1), &holds(&[1, 2])).unwrap();
    crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine").unwrap();
    let same = same(holds(&[1, 2]).pages.iter().map(|p| p.print));
    let read = |at: i64, when: &str| {
        let fact = |what: &str, value: &str| Fact {
            about: same.as_bytes().to_vec(),
            what: what.into(),
            spot: 0,
            value: value.into(),
            at,
        };
        shelf.heard(&[fact("place", "2"), fact("when", when)]).unwrap();
        shelf
            .db
            .one("select seen from work where same = ?", [same.as_bytes()], |r| r.get::<_, i64>(0))
            .unwrap()
            .unwrap()
    };
    assert_eq!(read(1000, "400"), 400);
    for (at, odd) in (1001..).zip(["", "0", "-5", "07", "4e2", "400 ", "soon", "1002000", "99999999999999999999"]) {
        assert_eq!((read(at, odd), shelf.when(same.as_bytes(), at).unwrap()), (at, at), "{odd}");
    }
}

#[test]
fn a_future_position_cannot_decide_another_chapters_next_edit() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
    shelf.save(Path::new("/comics/Low Tide/Chapter 1.cbz"), stamp(1), &holds(&[1, 2, 3]))?;
    crate::sign::publish(&shelf, &SecretKey::from_bytes([[1; 32]; 2]), "Mine")?;
    let id = same(holds(&[1, 2, 3]).pages.iter().map(|p| p.print));
    let book = shelf.like(&id)?.remove(0);
    let page = |about: Vec<u8>, at, value: &str| Fact { about, what: "place".into(), spot: 0, value: value.into(), at };
    let now = shelf.tick()?;
    let future = now + 10 * 365 * 86_400_000;
    let other = page(vec![9; 32], future, "1");
    shelf.hear(std::slice::from_ref(&other))?;
    for _ in 0..30 {
        shelf.read_to(&book, 1, false)?;
    }
    let later = page(id.as_bytes().to_vec(), now + 86_400_000, "2");
    assert_eq!(shelf.hear(std::slice::from_ref(&later))?, 1);
    assert!(shelf.facts()?.contains(&other));
    assert_eq!(shelf.like(&id)?[0].at.page, Some(2));
    assert_eq!(shelf.read_to(&book, 1, false)?.page, Some(1));
    Ok(())
}

#[test]
fn a_future_read_does_not_date_bookmarks_settings_or_device_positions() -> R<()> {
    let here = crate::shelf::hidden::tests::Here::new(&[("Shy/1.cbz", &[11, 12, 13])]);
    let shelf = &here.shelf;
    let series = shelf.series_at(b"Shy/")?.unwrap();
    shelf.set("me", "here")?;
    let book = shelf.works(&[], 1)?.remove(0);
    let about = book.same.clone().unwrap();
    let tomorrow = shelf.tick()? + 86_400_000;
    let future = Fact { about: about.clone(), what: "place".into(), spot: 0, value: "1".into(), at: tomorrow * 2 };
    shelf.hear(std::slice::from_ref(&future))?;
    assert!(shelf.read_to(&book, 3, false)?.done);
    shelf.mark(&book, 2, false)?;
    shelf.say(b"here", "name", "Desk")?;
    let later = |about: &[u8], what: &str, spot, value: &str| Fact {
        about: about.into(),
        what: what.into(),
        spot,
        value: value.into(),
        at: tomorrow,
    };
    assert_eq!(
        shelf.hear(&[later(&about, "mark", 2, ""), later(b"here", "name", 0, "Home"), later(b"here", "now", 0, "")])?,
        3
    );
    assert!(shelf.marks_in(&book)?.is_empty());
    shelf.mark(&book, 2, false)?;
    assert_eq!(shelf.marks_in(&book)?, [2]);
    shelf.say(b"here", "name", "Phone")?;
    assert_eq!(shelf.said_of(b"here", "name")?.as_deref(), Some("Phone"));
    shelf.keep_private(&series, true)?;
    let hidden = shelf.facts()?;
    assert!(shelf.is_private(&series)?);
    shelf.keep_private(&series, false)?;
    shelf.hear(&hidden)?;
    assert!(!shelf.is_private(&series)?);
    Ok(())
}
