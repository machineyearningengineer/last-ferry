//! A lost availability probe says nothing about other lines to the same ferry.
use ferry_core::{
    Crowd, Have,
    crowd::{Next, PATIENCE, Said, Went},
};

#[test]
fn a_quiet_probe_keeps_only_the_pages_already_offered() {
    let mut crowd = Crowd::new(2, Have::none(2), 0);
    let who = crowd.join(true);
    crowd.says(who, Said::Quiet);
    assert_eq!(crowd.next(0, None), Next::Stuck);
    let mut offered = Have::none(2);
    offered.add(1);
    crowd.says(who, Said::Has(offered));
    crowd.says(who, Said::Quiet);
    let ask = Next::Ask { page: 1, who };
    assert_eq!(crowd.next(0, None), ask);
    crowd.went(0, 1, who, Went::Nothing);
    assert_eq!(crowd.next(1, None), Next::Wait);
    assert_eq!(crowd.next(250, None), ask);
    crowd.went(250, 1, who, Went::Sent(1));
    assert_eq!(crowd.next(250, None), Next::Stuck);
}

#[test]
fn quiet_probes_neither_restore_a_departed_ferry_nor_extend_the_retry_limit() {
    let mut crowd = Crowd::new(1, Have::none(1), 0);
    let who = crowd.join(true);
    crowd.says(who, Said::Has(Have::all(1)));
    crowd.says(who, Said::Gone);
    crowd.says(who, Said::Quiet);
    assert_eq!(crowd.next(0, None), Next::Stuck);
    crowd.says(who, Said::Has(Have::all(1)));
    for attempt in 0..PATIENCE {
        let now = u64::from(attempt).saturating_mul(10000);
        assert_eq!(crowd.next(now, None), Next::Ask { page: 0, who });
        crowd.went(now, 0, who, Went::Nothing);
        crowd.says(who, Said::Quiet);
    }
    assert!(crowd.over(who));
    assert_eq!(crowd.next(u64::MAX, None), Next::Stuck);
}
