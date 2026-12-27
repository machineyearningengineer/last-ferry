use super::{Crowd, Have, Next, Said};

#[test]
fn reading_reserves_two_places_before_the_scarcest_page() {
    let mut crowd = Crowd::new(10, Have::none(10), 7);
    let (all, most) = (crowd.join(true), crowd.join(true));
    let mut common = Have::all(10);
    common.remove(9);
    crowd.says(all, Said::Has(Have::all(10)));
    crowd.says(most, Said::Has(common));
    for (at, expected) in [(3, 3), (3, 4), (3, 9), (6, 6), (6, 7)] {
        assert!(matches!(crowd.next(0, Some(at)), Next::Ask { page, .. } if page == expected));
    }
}
