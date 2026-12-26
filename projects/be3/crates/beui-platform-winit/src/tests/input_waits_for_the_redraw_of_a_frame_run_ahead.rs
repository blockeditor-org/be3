use super::*;
use crate::presents::{Presents, REDRAW_WAIT};
use std::time::Duration;

#[test]
fn input_waits_for_the_redraw_of_a_frame_run_ahead() {
    let start = Instant::now();
    let mut presents = Presents::default();
    assert!(presents.may_run(start));
    presents.ran_ahead(start);
    // A mouse reporting every millisecond runs no frame of its own until the redraw.
    for moved in 1..10 {
        let at = start + Duration::from_millis(moved);
        assert!(!presents.may_run(at));
    }
    assert_eq!(presents.held_until(), Some(start + REDRAW_WAIT));
    presents.redrawn();
    assert!(presents.may_run(start + Duration::from_millis(10)));
    assert_eq!(presents.held_until(), None);
}
