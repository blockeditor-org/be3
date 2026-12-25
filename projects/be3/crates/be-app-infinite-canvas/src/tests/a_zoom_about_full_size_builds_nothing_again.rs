use super::*;
use be_sdk_beui::beui::{Rect, pos2};

/// Shapes smaller than are built once zoomed out, in view at a zoom that wavers about full size;
/// then zoomed out without motion, as on e-paper, which builds the rest in a single frame.
#[test]
fn a_zoom_about_full_size_builds_nothing_again() {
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
    let out = zoom(&mut editor, 0.5);
    assert!(
        out + shapes.len() <= full,
        "a pixel or two wide, {out} of {full} nodes"
    );
    assert_eq!(zoom(&mut editor, 1.0), full);
}
