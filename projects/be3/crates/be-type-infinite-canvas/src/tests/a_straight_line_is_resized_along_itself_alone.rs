use super::*;

/// Its box is one thick, and a resize never asks for less than it lets a person drag: what is made
/// of its other side would grow with each.
#[test]
fn a_straight_line_is_resized_along_itself_alone() {
    let mut line = CanvasEntity::path(&[CanvasPoint::new(0.0, 5.0), CanvasPoint::new(100.0, 5.0)]);
    for step in 1..=10_u8 {
        line.set_size(CanvasPoint::new(100.0 + f32::from(step) * 10.0, 4.0));
    }
    let ends = line.world_points();
    assert_eq!((ends[0].x, ends[0].y), (-50.0, 5.0));
    assert_eq!((ends[1].x, ends[1].y), (150.0, 5.0));
    let thick = |y: f32| line.inside(CanvasPoint::new(0.0, y)).y;
    assert_eq!(thick(6.0) - thick(5.0), 1.0);
}
