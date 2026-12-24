use super::*;
use crate::reactive::*;

#[test]
fn a_held_finger_lifts_a_row_of_a_collection_that_has_no_menu() {
    let _root = crate::reactive::RootScope::new();
    let mut lists = LongCollections::new([4, 0]);
    let (from, onto) = (lists.at(0), lists.at(3) + Vec2::new(0.0, 10.0));
    lists.harness.touch(TouchPhase::Start, from);
    lists.harness.advance(crate::input::LONG_PRESS_DELAY);
    lists.harness.frame(Vec::new());
    lists.harness.touch(TouchPhase::Move, onto);
    lists.harness.frame(Vec::new());
    lists.harness.touch(TouchPhase::End, onto);
    lists.harness.settle();
    assert_eq!(lists.drops.get_untracked(), [(0, 0, Some(3))]);
}
