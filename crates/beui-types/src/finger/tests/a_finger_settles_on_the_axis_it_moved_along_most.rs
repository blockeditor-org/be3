use super::*;

#[test]
fn a_finger_settles_on_the_axis_it_moved_along_most() {
    let along = |movement| settle_finger(movement, SLOP, false, &[]).map(|s| s.axis);
    assert_eq!(along(Vec2::new(12.0, 3.0)), Some(Direction::Horizontal));
    assert_eq!(along(Vec2::new(-3.0, -12.0)), Some(Direction::Vertical));
    assert_eq!(
        along(Vec2::new(8.0, 8.0)),
        Some(Direction::Vertical),
        "a tie is vertical"
    );
}
