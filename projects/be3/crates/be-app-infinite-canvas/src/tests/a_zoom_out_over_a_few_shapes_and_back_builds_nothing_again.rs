use super::*;
use be_sdk_beui::beui::{Rect, pos2};

/// Shapes smaller than are built where they are first seen zoomed out, on a board of few.
#[test]
fn a_zoom_out_over_a_few_shapes_and_back_builds_nothing_again() {
    let shapes: Vec<CanvasEntity> = (0..200)
        .map(|index| {
            let at = CanvasPoint::new(
                (index % 20) as f32 * 20.0 - 200.0,
                (index / 20) as f32 * 20.0 - 100.0,
            );
            let mut shape = placed(index + 1, CanvasShape::Rectangle, at);
            shape.transform.size = CanvasPoint::new(3.0, 3.0);
            shape
        })
        .collect();
    let mut editor = editor(&shapes);
    let size = editor.rect().size();
    let zoom = |editor: &mut BeuiTest<CanvasRoot>, scale: f32| {
        let center = pos2(size.x / 2.0, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * scale), scale);
        editor.run();
        editor.settle();
        editor.document().performance().latest().nodes
    };
    let full = zoom(&mut editor, 1.0);
    assert_eq!(zoom(&mut editor, 0.9), full);
    assert_eq!(zoom(&mut editor, 1.0), full);
    assert_eq!(zoom(&mut editor, 0.3), full, "a pixel wide, and few");
    assert_eq!(zoom(&mut editor, 1.0), full);
}
