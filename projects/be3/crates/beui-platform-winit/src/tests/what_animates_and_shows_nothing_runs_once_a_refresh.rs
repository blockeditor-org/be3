use super::*;
use crate::presents::next_frame;
use std::time::Duration;

#[test]
fn what_animates_and_shows_nothing_runs_once_a_refresh() {
    let began = Instant::now();
    let refresh = Duration::from_micros(16_667);
    let now = began + Duration::from_millis(1);
    let due = |wait, shows| next_frame(wait, shows, (began, refresh), now);
    assert_eq!(
        due(Duration::ZERO, false),
        Some(began + refresh),
        "not as fast as it answers"
    );
    assert_eq!(
        due(Duration::ZERO, true),
        Some(now),
        "one that shows something is held back by its redraw"
    );
    let blink = Duration::from_millis(500);
    assert_eq!(
        due(blink, false),
        Some(now + blink),
        "a timer keeps its time"
    );
}
