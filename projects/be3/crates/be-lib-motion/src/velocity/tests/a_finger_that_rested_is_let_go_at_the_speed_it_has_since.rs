use super::*;

/// How fast a finger is let go that moved at 1000 points a second for 64 ms, rested for `rest` and
/// went on by `on`, each its milliseconds after the one before and by its points, lifting where it
/// was 6 ms after.
fn lifted(rest: u64, on: &[(u64, f32)]) -> f32 {
    let mut now = Instant::now();
    let mut place = 0.0;
    let mut tracked = Velocity::new(now, pos2(0.0, place));
    let moved = [(8, 8.0); 8].into_iter();
    let mut waited = rest;
    let on = on
        .iter()
        .map(|(after, by)| (after + std::mem::take(&mut waited), *by));
    for (after, by) in moved.chain(on) {
        now += Duration::from_millis(after);
        place += by;
        tracked.sample(now, pos2(0.0, place));
    }
    now += Duration::from_millis(6);
    tracked.sample(now, pos2(0.0, place));
    tracked.at(now).y
}

#[test]
fn a_finger_that_rested_is_let_go_at_the_speed_it_has_since() {
    for rest in [40, 48, 64, 90, 300] {
        // It slips by a point as it lifts, on or back: no throw, and never the other way.
        for slip in [1.0, -1.0] {
            let speed = lifted(rest, &[(1, slip)]);
            assert!(
                speed * slip > 0.0 && speed.abs() < 30.0,
                "{speed} after a rest of {rest} ms and a slip of {slip}"
            );
        }
        // It flicks on after the rest.
        let speed = lifted(rest, &[(8, 8.0), (8, 8.0), (8, 8.0)]);
        assert!(speed > 700.0, "{speed} after a rest of {rest} ms");
    }
    let still = lifted(48, &[]);
    assert!(still > 900.0, "lifting at once, it goes on at {still}");

    // Frames slower than a rest still tell its speed.
    let start = Instant::now();
    let mut slow = Velocity::new(start, pos2(0.0, 0.0));
    for frame in 1..=4 {
        let at = Duration::from_millis(50 * frame);
        slow.sample(start + at, pos2(0.0, 50.0 * frame as f32));
    }
    let speed = slow.at(start + Duration::from_millis(200)).y;
    assert!((speed - 1000.0).abs() < 1.0, "{speed}");
}
