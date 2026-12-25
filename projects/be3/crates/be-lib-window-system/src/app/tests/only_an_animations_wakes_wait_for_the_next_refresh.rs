use super::*;

/// Input to an app at rest, or waiting on a timer, is taken in at once.
#[test]
fn only_an_animations_wakes_wait_for_the_next_refresh() {
    let refresh = Duration::from_micros(16_667);
    let holds = |repaint_after: Duration, unpaced: bool| {
        let frame = Frame {
            pending: false,
            deferred: false,
            repaint: false,
            repaint_after,
            animating: false,
            unpaced,
        };
        frame.holds_wakes(false, refresh)
    };
    assert!(holds(Duration::ZERO, false));
    assert!(holds(refresh, false));
    assert!(!holds(Duration::ZERO, true));
    assert!(!holds(Duration::from_millis(500), false));
    assert!(!holds(Duration::MAX, false));
}
