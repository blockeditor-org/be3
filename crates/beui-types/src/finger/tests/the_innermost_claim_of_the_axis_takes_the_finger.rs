use super::*;

#[test]
fn the_innermost_claim_of_the_axis_takes_the_finger() {
    // A horizontal swipe row inside a vertical scroll, inside a canvas.
    let claims = [
        FingerMoves::Along(Direction::Horizontal),
        FingerMoves::Along(Direction::Vertical),
        FingerMoves::All,
    ];
    let sideways = settle_finger(Vec2::new(20.0, 2.0), SLOP, false, &claims).unwrap();
    assert_eq!(
        sideways.claimant,
        Some(0),
        "the row takes a sideways finger"
    );
    let down = settle_finger(Vec2::new(2.0, 20.0), SLOP, false, &claims).unwrap();
    assert_eq!(down.claimant, Some(1), "the scroll takes a finger down");
}
