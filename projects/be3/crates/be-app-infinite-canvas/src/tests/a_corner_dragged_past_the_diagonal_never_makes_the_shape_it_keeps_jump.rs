use super::*;
use crate::geometry::{ResizeHandle, SelectionFrame, resize_entities};

/// A corner that keeps the shape follows the side pulled further out: wider than it was but lower,
/// it must not change size at once as the pointer goes from one to the other.
#[test]
fn a_corner_dragged_past_the_diagonal_never_makes_the_shape_it_keeps_jump() {
    let card = card();
    let frame = SelectionFrame::from_world_rect(entity_bounds(&card));
    let (corner, size) = (frame.local_bounds().max, frame.local_bounds().size());
    let handle = ResizeHandle { x: 1, y: 1 };
    let width = |step: i32| {
        // Out to the right by a third, and down from a third shorter to a third taller.
        let along = step as f32 / 100.0;
        let to = CanvasPoint::new(
            corner.x + size.x / 3.0 - size.x * along / 2.0,
            corner.y - size.y / 3.0 + size.y * along / 2.0,
        );
        let resized = resize_entities(handle, frame, to, std::slice::from_ref(&card), true, false);
        resized[0].transform().size.x
    };
    for step in 1..=100 {
        let (before, after) = (width(step - 1), width(step));
        assert!(
            (after - before).abs() <= size.x / 100.0,
            "step {step} took it from {before} to {after}"
        );
    }
}
