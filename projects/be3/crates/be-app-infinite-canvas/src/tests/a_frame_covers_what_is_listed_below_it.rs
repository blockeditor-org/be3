use super::*;

/// The frame, held by another, shows its own dots over it. What is covered is neither picked nor
/// erased there.
#[test]
fn a_frame_covers_what_is_listed_below_it() {
    let mut outer = frame(9, CanvasPoint::default(), CanvasPoint::new(400.0, 260.0));
    outer.center_at(CanvasPoint::default());
    let mut below = slab(1, CanvasPoint::new(-100.0, 0.0));
    below.name_holder(outer.id);
    let mut inner = frame(10, CanvasPoint::default(), CanvasPoint::new(200.0, 180.0));
    inner.name_holder(outer.id);
    let mut above = slab(2, CanvasPoint::new(60.0, 0.0));
    above.name_holder(outer.id);
    let mut editor = vector_editor(&[outer, below.clone(), inner, above.clone()]);
    let shown = editor.rect_of(&format!("infinite-canvas.entity.{}", below.id));
    let (seen, covered) = (
        shown.center() - Vec2::new(40.0, 0.0),
        shown.center() + Vec2::new(30.0, 0.0),
    );
    assert!(shown.contains(seen) && shown.contains(covered));
    editor.snapshot("a_frame_covers_what_is_listed_below_it");

    let selected = |editor: &BeuiTest<CanvasRoot>| editor.label("infinite-canvas.selection");
    editor.click(covered);
    assert_eq!(selected(&editor), "Canvas");
    editor.click(seen);
    assert_eq!(selected(&editor), "Rectangle selected");

    let left = |editor: &BeuiTest<CanvasRoot>| entities(editor).len();
    editor.click("infinite-canvas.dock.tool.Eraser");
    editor.drag(covered, covered + Vec2::new(0.0, 20.0));
    assert_eq!(left(&editor), 4);
    editor.drag(seen, seen + Vec2::new(0.0, 20.0));
    assert_eq!(left(&editor), 3);
}
