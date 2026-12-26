use std::time::{Duration, Instant};

#[test]
fn a_real_clock_places_an_instant_ahead_of_now_that_far_ahead() {
    let clock = crate::Clock::real();
    // The clock starts at its first reading, and places nothing before that.
    clock.now();
    let base = Instant::now();
    let gap = clock.at(base + Duration::from_secs(1)) - clock.at(base);
    assert_eq!(gap, Duration::from_secs(1));
}
