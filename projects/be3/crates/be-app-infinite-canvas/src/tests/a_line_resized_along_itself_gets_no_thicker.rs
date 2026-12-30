use super::*;
use crate::geometry::{ResizeHandle, SelectionFrame, resize_entities};

/// Its box may be thinner than what is dragged can be made.
#[test]
fn a_line_resized_along_itself_gets_no_thicker() {
    let mut line = path(
        Uuid::from_u128(1),
        &[CanvasPoint::new(0.0, 0.0), CanvasPoint::new(100.0, 0.5)],
    );
    let handle = ResizeHandle { x: 1, y: 0 };
    for step in 1..=10 {
        let frame = SelectionFrame {
            center: line.transform().center,
            size: line.transform().size,
            rotation: 0.0,
        };
        let to = CanvasPoint::new(100.0 + step as f32 * 10.0, 0.0);
        let resized = resize_entities(handle, frame, to, &[line], false, false, false);
        line = resized.into_iter().next().unwrap();
    }
    let ends = line.world_points();
    assert!((ends[1].x - ends[0].x - 200.0).abs() < 0.01);
    assert!((ends[1].y - ends[0].y - 0.5).abs() < 0.01);
}
