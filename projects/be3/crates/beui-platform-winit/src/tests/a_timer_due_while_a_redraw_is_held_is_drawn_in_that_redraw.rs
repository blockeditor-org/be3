use super::*;
use crate::presents::redraw_runs_frame;
use std::time::Duration;

#[test]
fn a_timer_due_while_a_redraw_is_held_is_drawn_in_that_redraw() {
    let refresh = Some(Duration::from_micros(4_167));
    let ran = Instant::now();
    let ahead = (Some(ran), refresh);
    let redraw = ran + Duration::from_millis(30);
    assert!(
        !redraw_runs_frame(true, false, None, ahead, redraw),
        "a current frame run ahead is presented"
    );
    assert!(!redraw_runs_frame(
        true,
        false,
        Some(redraw + Duration::from_millis(3)),
        ahead,
        redraw
    ));
    // An animation asks for its next frame at once, or a refresh on: the frame run ahead is it.
    for asked in [ran, ran + Duration::from_micros(4_167)] {
        assert!(
            !redraw_runs_frame(true, false, Some(asked), ahead, redraw),
            "an animation's next frame landing at the redraw runs no second frame"
        );
    }
    assert!(
        !redraw_runs_frame(true, false, Some(ran), (Some(ran), None), redraw),
        "nor on a display whose refresh is unknown"
    );
    // A caret's blink that came due while the redraw was held.
    assert!(
        redraw_runs_frame(
            true,
            false,
            Some(ran + Duration::from_millis(20)),
            ahead,
            redraw
        ),
        "a timer that came due while the redraw was held runs a frame before the present"
    );
    assert!(
        redraw_runs_frame(true, true, None, ahead, redraw),
        "input since runs a frame"
    );
    assert!(
        redraw_runs_frame(false, false, None, ahead, redraw),
        "nothing run ahead runs a frame"
    );
}
