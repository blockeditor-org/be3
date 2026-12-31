use super::*;

/// The name is as wide as it is written, not as its frame.
#[test]
fn what_lies_beside_a_frames_name_is_picked() {
    let framed = frame(2, CanvasPoint::default(), CanvasPoint::new(500.0, 200.0));
    let beside = slab(1, CanvasPoint::new(150.0, -100.0));
    let mut editor = vector_editor(&[beside, framed]);
    let center = editor.rect_of("infinite-canvas.canvas").center();
    editor.click(center + Vec2::new(150.0, -106.0));
    editor.settle();
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "Rectangle selected"
    );
    editor.click(center + Vec2::new(-244.0, -106.0));
    editor.settle();
    assert_eq!(editor.label("infinite-canvas.selection"), "Frame selected");
}
