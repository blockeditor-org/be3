use super::*;
use crate::presents::Presents;
use std::time::Duration;

#[test]
fn wakes_within_a_refresh_of_the_last_frame_share_the_next() {
    let refresh = Duration::from_micros(4_167);
    let start = Instant::now();
    let mut presents = Presents::default();
    assert_eq!(presents.wake_at(start, Some(refresh)), start, "before any frame, at once");
    presents.started(start);
    // A keystroke's chain: the block store's publish 1 ms after the frame, the apps' answers
    // 3 ms after: both wait for the frame a refresh after the last began.
    for after in [1, 3] {
        let woken = start + Duration::from_millis(after);
        assert_eq!(presents.wake_at(woken, Some(refresh)), start + refresh);
    }
    let late = start + Duration::from_millis(10);
    assert_eq!(presents.wake_at(late, Some(refresh)), late, "a refresh later, at once");
    assert_eq!(
        presents.wake_at(start, None),
        start,
        "a display whose refresh is unknown runs it at once"
    );
}
