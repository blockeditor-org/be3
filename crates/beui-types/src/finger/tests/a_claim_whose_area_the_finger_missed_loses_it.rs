use super::*;

#[test]
fn a_claim_whose_area_the_finger_missed_loses_it() {
    // A drawing surface narrowed to part of its node, handed over as `None` where the
    // finger landed outside it, loses a finger the scroll around it takes.
    let claims = [FingerMoves::None, FingerMoves::Along(Direction::Vertical)];
    let down = settle_on(Direction::Vertical, false, &claims);
    assert_eq!(down.claimant, Some(1));
    assert_eq!(down.cancelled, vec![0]);
}
