use super::*;

#[test]
fn what_covers_the_view_is_a_surface_to_a_finger_until_it_is_selected() {
    let mut ground = slab(1, CanvasPoint::default());
    ground.set_transform(CanvasTransform::new(
        CanvasPoint::new(1815.0, 0.0),
        CanvasPoint::new(4000.0, 4000.0),
        0.0,
    ));
    let shapes = [ground, slab(2, CanvasPoint::default())];
    let mut editor = vector_phone(&shapes);
    let small = format!("infinite-canvas.entity.{}", shapes[1].id);
    // So near that it reaches past every edge but the left, which it leaves ten points of bare.
    look(&mut editor, Pos2::new(195.0, 300.0), 1.0);
    editor.settle();
    let by = Vec2::new(40.0, 30.0);
    let beside =
        |editor: &BeuiTest<CanvasRoot>| editor.rect_of(&small).left_top() - Vec2::new(30.0, 30.0);

    let from = beside(&editor);
    let went = finger_drags(&mut editor, from, by, shapes[1].id);
    assert!(went.x > 20.0 && went.y > 15.0, "the canvas moves: {went:?}");
    assert_eq!(entities(&editor), shapes);
    assert!(!editor.shown("infinite-canvas.selection-bar"));

    let from = beside(&editor);
    editor.tap(from);
    editor.settle();
    assert!(
        editor.shown("infinite-canvas.selection-bar"),
        "a tap picks it"
    );
    // The next press is no second tap.
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    let from = beside(&editor);
    let went = finger_drags(&mut editor, from, by, shapes[1].id);
    assert_eq!(went, Vec2::ZERO, "the canvas stays");
    let moved = entities(&editor);
    assert_ne!(moved[0].transform(), shapes[0].transform(), "it moves");
    assert_eq!(moved[1], shapes[1]);
}
