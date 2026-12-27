use super::*;
use crate::entry::tests::Home;
use std::net::Ipv4Addr;

fn open(home: &Home) -> R<Shelf> {
    Shelf::open(&home.0.join("home"), &home.0.join("comics"))
}

fn send(day: &mut Day, shelf: &Shelf, at: u64, who: IpAddr, requested: u64, left: u64) -> R<()> {
    let started = day.take(at, who, requested, Some(20 * GB)).unwrap();
    day.finish(shelf, started, who, requested, left)
}

#[test]
fn two_sends_in_one_second_are_counted_without_a_third_request() -> R<()> {
    let home = Home::new("limit-tail");
    let shelf = open(&home)?;
    let who = Ipv4Addr::new(10, 0, 0, 1).into();
    let mut day = Day::default();
    let at = now();
    send(&mut day, &shelf, at, who, 100, 0)?;
    send(&mut day, &shelf, at, who, 200, 30)?;
    assert_eq!(today(&shelf)?.0, 270);
    Ok(())
}

#[test]
fn counters_roll_over_together_and_late_finishes_do_not_charge_tomorrow() -> R<()> {
    let home = Home::new("limit-roll");
    let shelf = open(&home)?;
    let (ann, ben) = (Ipv4Addr::LOCALHOST.into(), std::net::Ipv6Addr::LOCALHOST.into());
    let yesterday = now() - DAY;
    shelf.set("sent", &json!([yesterday, 500]).to_string())?;
    let mut day = Day::last(&shelf)?;
    let pending = day.take(yesterday, ann, 99, None).unwrap();
    send(&mut day, &shelf, yesterday, ben, 100, 30)?;
    assert_eq!(kept(&shelf)?, (yesterday, 570));
    send(&mut day, &shelf, yesterday + DAY, ben, 25, 0)?;
    day.finish(&shelf, pending, ann, 99, 1)?;
    assert_eq!(kept(&shelf)?, (yesterday + DAY, 25));
    Ok(())
}

#[test]
fn reopening_uses_only_the_largest_previous_share() -> R<()> {
    let home = Home::new("limit-peak");
    let shelf = open(&home)?;
    let (ann, ben) = (Ipv4Addr::LOCALHOST.into(), std::net::Ipv6Addr::LOCALHOST.into());
    let at = now();
    let mut day = Day::default();
    send(&mut day, &shelf, at, ann, 5 * GB, GB)?;
    send(&mut day, &shelf, at, ben, 4 * GB, 0)?;
    let mut again = Day::last(&shelf)?;
    assert!(again.each.is_empty());
    assert!(again.take(at, ann, 4 * GB + 1, Some(20 * GB)).is_none());
    send(&mut again, &shelf, at, ann, 4 * GB, 0)?;
    let mut twice = Day::last(&shelf)?;
    assert!(twice.take(at, ann, 1, Some(20 * GB)).is_none());
    assert!(twice.take(at + DAY, ben, 10 * GB, Some(20 * GB)).is_some());
    Ok(())
}

#[test]
fn restarting_after_half_the_allowance_does_not_grant_another_share() -> R<()> {
    let home = Home::new("limit-half");
    let shelf = open(&home)?;
    let who = Ipv4Addr::LOCALHOST.into();
    let at = now();
    send(&mut Day::default(), &shelf, at, who, 10 * GB, 0)?;
    assert!(Day::last(&shelf)?.take(at, who, 5 * GB, Some(20 * GB)).is_none());
    Ok(())
}
