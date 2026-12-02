use super::*;

#[test]
fn the_claims_that_do_not_take_the_axis_are_cancelled() {
    let claims = [
        FingerMoves::None,
        FingerMoves::Along(Direction::Horizontal),
        FingerMoves::Along(Direction::Vertical),
    ];
    let down = settle_finger(Vec2::new(0.0, 20.0), SLOP, false, &claims).unwrap();
    assert_eq!(down.claimant, Some(2));
    assert_eq!(down.cancelled, vec![0, 1]);
}
