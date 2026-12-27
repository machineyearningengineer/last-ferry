use super::*;

#[test]
fn a_later_bookmark_can_share_the_time_of_another_script_edit() {
    let old = made(5, &[1, 2, 3], 1, None);
    let all = [old.clone(), made(5, &[1, 9, 2, 3], 2, Some(old.print()))];
    let reader = Reader::with(&[&all[0]]);
    let live = &reader.shelf;
    does(live, &all[0], (0, 4, 2));
    runs(live, &all, &[(0, 4, 3), (0, 5, 3), (0, 5, 2)]);
    reader.gets(&all[1]);
    let about = live.work_of(&all[1].print()).unwrap().unwrap().same.unwrap();
    let at = live.facts().unwrap().iter().filter(|f| f.what == "mark").map(|f| f.at).max().unwrap();
    live.hear(&[Fact { about, what: "mark".into(), spot: 4, value: "1".into(), at }]).unwrap();
    assert_eq!(marks(live, &all[1]), [4]);
    live.put_back_all().unwrap();
    again(live);
    assert_eq!(marks(live, &all[0]), [2]);
    assert_eq!(marks(live, &all[1]), [3, 4]);
}

#[test]
fn a_bookmark_is_the_same_one_on_another_page() {
    let old = made(5, &[1, 2, 3], 1, None);
    let all = [old.clone(), made(5, &[1, 9, 2, 3], 2, Some(old.print()))];
    let reader = Reader::with(&[&all[0], &all[1]]);
    let live = &reader.shelf;
    runs(live, &all, &[(0, 4, 2), (0, 4, 3)]);
    assert_eq!(marks(live, &all[1]), [3, 4]);
    does(live, &all[1], (1, 5, 3)); // page 2 of the old one
    live.put_back_all().unwrap();
    assert_eq!((marks(live, &all[0]), marks(live, &all[1])), (vec![2], vec![]));
}
