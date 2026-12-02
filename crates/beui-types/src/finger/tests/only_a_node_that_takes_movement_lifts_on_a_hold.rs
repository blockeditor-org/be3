use super::*;

#[test]
fn only_a_node_that_takes_movement_lifts_on_a_hold() {
    assert!(!FingerMoves::None.lifts_on_hold(true));
    assert!(FingerMoves::Along(Direction::Horizontal).lifts_on_hold(true));
    assert!(FingerMoves::AfterHold.lifts_on_hold(true));
    assert!(!FingerMoves::AfterHold.lifts_on_hold(false));
}
