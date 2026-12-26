use super::*;

/// How fast a finger is let go that `path` moves, sampled each `every` milliseconds for `span`,
/// and that lifts 6 ms after.
fn lifted(span: u64, every: u64, path: impl Fn(f32) -> f32) -> f32 {
    let start = Instant::now();
    let mut tracked = Velocity::new(start, pos2(0.0, path(0.0)));
    for at in (every..=span).step_by(every as usize) {
        let at = Duration::from_millis(at);
        tracked.sample(start + at, pos2(0.0, path(at.as_secs_f32())));
    }
    let lifts = start + Duration::from_millis(span + 6);
    tracked.sample(lifts, pos2(0.0, path(span as f32 / 1000.0)));
    tracked.at(lifts).y
}

#[track_caller]
fn is_about(speed: f32, expected: f32) {
    assert!(
        (speed - expected).abs() < expected.abs() * 0.02,
        "{speed} is not about {expected}"
    );
}

#[test]
fn a_finger_is_let_go_at_the_speed_it_has_as_it_lifts() {
    is_about(lifted(200, 8, |at| 900.0 * at), 900.0);
    // Two samples give a line.
    is_about(lifted(8, 8, |at| 900.0 * at), 900.0);

    // Swipes that speed up all the way: a mean over them says half.
    for span in [24, 64, 80] {
        let seconds = span as f32 / 1000.0;
        let path = |at: f32| -600.0 * at * at / seconds;
        is_about(lifted(span, 8, path), -1200.0);
    }
    // One that slows down is let go no faster than it ends.
    is_about(lifted(80, 8, |at| 1000.0 * at - 5000.0 * at * at), 200.0);
}
