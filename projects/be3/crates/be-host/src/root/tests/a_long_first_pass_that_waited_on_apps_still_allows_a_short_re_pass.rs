use crate::root::another_root_pass;
use std::time::{Duration, Instant};

#[test]
fn a_long_first_pass_that_waited_on_apps_still_allows_a_short_re_pass() {
    // At 240 Hz: the first pass took 3.5 ms, 3.2 of them waiting for the apps to draw, and
    // 1 ms of the frame is left. A re-pass takes only what already arrived, about the 0.3 ms
    // of the root's own work, so it fits.
    let now = Instant::now();
    let deadline = now + Duration::from_millis(1);
    let (took, waited) = (Duration::from_micros(3500), Duration::from_micros(3200));
    assert!(another_root_pass(
        true,
        1,
        (now, took.saturating_sub(waited)),
        deadline,
        None
    ));
    assert!(
        !another_root_pass(true, 1, (now, took), deadline, None),
        "counting the wait would have skipped it"
    );
}
