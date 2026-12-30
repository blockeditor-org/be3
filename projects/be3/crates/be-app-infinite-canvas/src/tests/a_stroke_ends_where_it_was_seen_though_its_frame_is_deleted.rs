use super::*;

/// The frame is deleted on another device before what was drawn on it here gets there.
#[test]
fn a_stroke_ends_where_it_was_seen_though_its_frame_is_deleted() {
    let mut frame = frame(9, CanvasPoint::default(), CanvasPoint::new(200.0, 200.0));
    frame.center_at(CanvasPoint::new(-60.0, 10.0));
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let canvas = [frame.clone(), mark.clone()];
    let mut first = vector_editor(&canvas);
    let mut second = vector_editor(&canvas);
    join_session(&mut first, &mut second);
    let at = on_screen(&first, &mark);
    first.click("infinite-canvas.dock.tool.Pen");
    first.drag(at(-100.0, 50.0), at(-20.0, 60.0));
    let ids = vec![frame.id];
    apply(&mut second, InfiniteCanvasOperation::Remove { ids });
    sync(&mut first, &mut second);
    let stroke = |editor: &BeuiTest<CanvasRoot>| {
        let all = entities(editor).into_iter();
        let mut strokes = all.filter(|held| held.shape == CanvasShape::Freehand);
        strokes.next().expect("the stroke is there")
    };
    let (kept, let_out) = (stroke(&first), stroke(&second));
    assert_eq!(kept.holder(), Some(frame.id));
    assert_eq!(let_out.holder(), None);
    assert_eq!(kept.transform(), let_out.transform());
}
