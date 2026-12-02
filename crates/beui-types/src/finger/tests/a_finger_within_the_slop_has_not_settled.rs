use super::*;

#[test]
fn a_finger_within_the_slop_has_not_settled() {
    assert_eq!(
        settle_finger(Vec2::new(6.0, 6.0), SLOP, false, &[FingerMoves::All]),
        None
    );
}
