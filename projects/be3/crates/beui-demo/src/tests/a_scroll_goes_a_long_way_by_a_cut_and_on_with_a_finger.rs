use super::*;
use beui::TouchPhase;
use std::time::Duration;

/// A finger that lands while the pictures still move scrolls on from where the scroll is.
#[test]
fn a_scroll_goes_a_long_way_by_a_cut_and_on_with_a_finger() {
    let mut test = alone(PHONE, Page::Rows);
    reveal(&mut test, "demo.jump");
    test.click("demo.jump.end");
    let step = |test: &mut DocumentTest, by: u64| {
        test.advance(Duration::from_millis(by));
        test.frame(Vec::new());
        test.record();
    };
    step(&mut test, 6);
    step(&mut test, 16);
    let rested = test.rect_of("demo.jump.23").top();
    let start = test.rect_of("demo.jump").center();
    test.fingers(TouchPhase::Start, &[(1, start)]);
    for moved in [20.0, 60.0] {
        test.fingers(TouchPhase::Move, &[(1, start + Vec2::new(0.0, moved))]);
        step(&mut test, 16);
    }
    let carried = test.rect_of("demo.jump.23").top();
    assert!(carried > rested + 30.0, "the finger carries it from there");
    test.advance(Duration::from_millis(200));
    test.fingers(TouchPhase::End, &[(1, start + Vec2::new(0.0, 60.0))]);
    test.settle();
    test.record();
    test.snapshot("a_scroll_goes_a_long_way_by_a_cut_and_on_with_a_finger");
}
