use super::*;
use crate::presents::redraw_runs_frame;
use std::time::Duration;

#[test]
fn a_timer_due_while_a_redraw_is_held_is_drawn_in_that_redraw() {
    let now = Instant::now();
    let earlier = now - Duration::from_millis(3);
    let later = now + Duration::from_millis(3);
    assert!(!redraw_runs_frame(true, false, None, now), "a current frame run ahead is presented");
    assert!(!redraw_runs_frame(true, false, Some(later), now));
    assert!(
        redraw_runs_frame(true, false, Some(earlier), now),
        "a timer that came due while the redraw was held runs a frame before the present"
    );
    assert!(redraw_runs_frame(true, true, None, now), "input since runs a frame");
    assert!(redraw_runs_frame(false, false, None, now), "nothing run ahead runs a frame");
}
