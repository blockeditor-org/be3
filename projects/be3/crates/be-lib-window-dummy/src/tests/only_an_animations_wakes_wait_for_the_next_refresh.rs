use super::*;
use crate::platform::holds_wakes;

/// Input to an app at rest, or waiting on a timer, is taken in at once.
#[test]
fn only_an_animations_wakes_wait_for_the_next_refresh() {
    let refresh = Duration::from_micros(16_667);
    assert!(holds_wakes(Some(Duration::ZERO), false));
    assert!(holds_wakes(Some(refresh), false));
    assert!(!holds_wakes(Some(Duration::ZERO), true));
    assert!(!holds_wakes(Some(Duration::from_millis(500)), false));
    assert!(!holds_wakes(None, false));
}
