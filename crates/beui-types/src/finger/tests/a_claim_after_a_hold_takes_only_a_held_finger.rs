use super::*;

#[test]
fn a_claim_after_a_hold_takes_only_a_held_finger() {
    let claims = [
        FingerMoves::AfterHold,
        FingerMoves::Along(Direction::Vertical),
    ];
    let moved = settle_finger(Vec2::new(0.0, 20.0), SLOP, false, &claims).unwrap();
    assert_eq!(moved.claimant, Some(1), "unheld, the scroll takes it");
    let held = settle_finger(Vec2::new(0.0, 20.0), SLOP, true, &claims).unwrap();
    assert_eq!(held.claimant, Some(0), "held first, the handle does");
}
