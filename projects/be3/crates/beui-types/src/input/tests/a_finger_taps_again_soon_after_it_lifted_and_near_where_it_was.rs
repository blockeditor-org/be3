use super::*;

use crate::window::WindowId;

fn after(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn a_finger_taps_again_soon_after_it_lifted_and_near_where_it_was() {
    let start = Instant::now();
    let at = Pos2::new(40.0, 30.0);
    // The clicks a second landing counts, `beside` the first and `late` after it lifted, where
    // the first took `long` and slipped by `slip`.
    let again = |long: u64, slip: f32, late: u64, beside: f32| {
        let mut counter = ClickCounter::default();
        let first = counter.count_tap(at, WindowId::MAIN, start);
        assert_eq!(first, 1);
        counter.finger_moved(at + Vec2::new(slip, 0.0));
        counter.finger_lifted(false, start + after(long));
        let second = at + Vec2::new(0.0, beside);
        counter.count_tap(second, WindowId::MAIN, start + after(long + late))
    };
    assert_eq!(again(80, 0.0, 100, 0.0), 2);
    assert_eq!(again(250, 5.0, 280, 30.0), 2, "a slow, sloppy double tap");
    assert_eq!(again(80, 0.0, 400, 0.0), 1, "too late");
    assert_eq!(again(80, 0.0, 100, 60.0), 1, "too far");
    assert_eq!(again(80, 20.0, 100, 0.0), 1, "the first was a drag");
    assert_eq!(again(600, 0.0, 100, 0.0), 1, "the first was a hold");
}
