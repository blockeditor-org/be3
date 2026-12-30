use super::*;

/// What is on a frame's plane is built as the plane comes into view, not only as the camera moves.
#[test]
fn what_a_frame_holds_comes_into_view_as_the_frame_is_dragged() {
    let frame = frame(
        9,
        CanvasPoint::new(1500.0, 0.0),
        CanvasPoint::new(3400.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(-100.0, 180.0));
    let mut far = slab(2, CanvasPoint::new(3000.0, 0.0));
    far.name_holder(frame.id);
    let mut near = slab(3, CanvasPoint::new(0.0, 0.0));
    near.name_holder(frame.id);
    let mut editor = vector_editor(&[mark.clone(), frame.clone(), far.clone(), near.clone()]);
    let built = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        let id = format!("infinite-canvas.entity.{id}");
        editor.document().find_test_id(&id).is_some()
    };
    assert!(built(&editor, near.id) && !built(&editor, far.id));

    for step in 1..=30 {
        let mut moved = frame.clone();
        moved.center_at(CanvasPoint::new(1500.0 - 100.0 * step as f32, 0.0));
        apply(
            &mut editor,
            InfiniteCanvasOperation::Update {
                entities: vec![moved],
            },
        );
        editor.run();
    }
    editor.settle();
    assert!(built(&editor, far.id) && !built(&editor, near.id));
    let (far, mark) = [far.id, mark.id]
        .map(|id| {
            editor
                .rect_of(&format!("infinite-canvas.entity.{id}"))
                .center()
        })
        .into();
    assert_eq!(far - mark, Vec2::new(100.0, -180.0));
}
