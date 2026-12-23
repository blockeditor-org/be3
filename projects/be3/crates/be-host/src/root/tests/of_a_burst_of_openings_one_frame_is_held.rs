use crate::root::{HOLDS_APART, SETTLING_PATIENCE, may_hold};
use std::time::Instant;

#[test]
fn of_a_burst_of_openings_one_frame_is_held() {
    let settled = Instant::now();
    assert!(may_hold(None, settled), "the first to open anything");
    assert!(
        !may_hold(Some(settled), settled + SETTLING_PATIENCE),
        "a tab that opens just after another shows as it comes"
    );
    assert!(
        may_hold(Some(settled), settled + HOLDS_APART),
        "one opened by itself is held again"
    );
}
