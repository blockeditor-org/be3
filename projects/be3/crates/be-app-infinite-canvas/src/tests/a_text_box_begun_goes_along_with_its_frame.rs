use super::*;

#[test]
fn a_text_box_begun_goes_along_with_its_frame() {
    let mut frame = frame(9, CanvasPoint::default(), CanvasPoint::new(200.0, 200.0));
    frame.center_at(CanvasPoint::new(-60.0, 10.0));
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    for empty in [true, false] {
        let mut inside = slab(2, CanvasPoint::default());
        inside.center_at(CanvasPoint::new(0.0, 60.0));
        inside.name_holder(frame.id);
        let mut canvas = vec![frame.clone(), mark.clone()];
        canvas.extend((!empty).then_some(inside));
        let mut editor = vector_editor(&canvas);
        let at = on_screen(&editor, &mark)(-100.0, -50.0);
        editor.click("infinite-canvas.dock.tool.Text");
        editor.click(at);
        let field = edited_text(&editor).expect("a text box is begun");
        let begun = editor.rect_of(&field);

        let mut moved = frame.clone();
        moved.center_at(CanvasPoint::new(-30.0, 30.0));
        let entities = vec![moved];
        apply(&mut editor, InfiniteCanvasOperation::Update { entities });
        editor.settle();
        let by = editor.rect_of(&field).min - begun.min;
        assert!(
            (by - Vec2::new(30.0, 20.0)).length() < 1.0,
            "it went {by:?}"
        );
        editor.type_text("Hi");
        let by = editor.rect_of(&field).min - begun.min;
        assert!(
            (by - Vec2::new(30.0, 20.0)).length() < 1.0,
            "written, {by:?}"
        );
    }
}
