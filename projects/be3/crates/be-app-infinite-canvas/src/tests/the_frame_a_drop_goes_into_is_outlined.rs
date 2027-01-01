use super::*;

#[test]
fn the_frame_a_drop_goes_into_is_outlined() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[frame, mark.clone()]);
    let at = on_screen(&editor, &mark);
    editor.down(at(160.0, 0.0), PointerButton::Primary);
    editor.hover(at(100.0, 0.0));
    editor.hover(at(0.0, 0.0));
    editor.settle();
    editor.snapshot("the_frame_a_drop_goes_into_is_outlined");
}
