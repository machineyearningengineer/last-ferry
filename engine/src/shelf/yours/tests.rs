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
