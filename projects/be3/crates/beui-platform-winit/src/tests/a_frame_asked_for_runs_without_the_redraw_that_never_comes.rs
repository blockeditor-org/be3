use super::*;
use crate::presents::{Presents, REDRAW_WAIT};
use std::time::Duration;

#[test]
fn a_frame_asked_for_runs_without_the_redraw_that_never_comes() {
    let start = Instant::now();
    let mut presents = Presents::default();
    assert_eq!(presents.without_redraw(), None);
    presents.asked(start);
    presents.asked(start + Duration::from_millis(50));
    assert_eq!(
        presents.without_redraw(),
        Some(start + REDRAW_WAIT),
        "wakes one after another do not put it off"
    );
    presents.started(start + REDRAW_WAIT);
    assert_eq!(presents.without_redraw(), None, "a frame ran for them");
}
