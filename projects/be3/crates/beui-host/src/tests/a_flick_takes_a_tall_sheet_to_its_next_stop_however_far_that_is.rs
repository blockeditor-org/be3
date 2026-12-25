use super::*;
use crate::reactive::*;

#[test]
fn a_flick_takes_a_tall_sheet_to_its_next_stop_however_far_that_is() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let document = sheet_of_rows(styled::Detent::Full, sheet, closed);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let pull = |harness: &mut Harness, by: f32, held: Duration| {
        harness.touch(TouchPhase::Start, pos2(200.0, 200.0));
        for step in 1..=8 {
            harness.advance(Duration::from_millis(16));
            harness.touch(
                TouchPhase::Move,
                pos2(200.0, 200.0 + by * step as f32 / 8.0),
            );
        }
        harness.advance(held);
        harness.touch(TouchPhase::End, pos2(200.0, 200.0 + by));
        harness.settle();
    };
    pull(&mut harness, 80.0, Duration::from_millis(500));
    assert_eq!(
        closed.get_untracked(),
        0,
        "put down a little lower, it goes back to its only stop"
    );
    pull(&mut harness, 30.0, Duration::ZERO);
    assert_eq!(closed.get_untracked(), 0, "and so it does after a slip");
    pull(&mut harness, 80.0, Duration::ZERO);
    assert_eq!(closed.get_untracked(), 1, "flicked, it closes");
}
