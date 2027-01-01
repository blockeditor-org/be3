use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_selection_around_the_view_pans_by_a_finger_beside_what_is_selected() {
    let shapes = [
        slab(1, CanvasPoint::new(-900.0, -900.0)),
        slab(2, CanvasPoint::default()),
        slab(3, CanvasPoint::new(900.0, 900.0)),
    ];
    let mut editor = vector_phone(&shapes);
    editor.tap(format!("infinite-canvas.entity.{}", shapes[1].id));
    editor.key(Key::A, Modifiers::CTRL);
    editor.settle();
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    assert!(
        editor.shown("infinite-canvas.selection-bar.group"),
        "all are selected"
    );
    let middle = format!("infinite-canvas.entity.{}", shapes[1].id);
    // So near that it reaches past every edge.
    look(&mut editor, Pos2::new(195.0, 300.0), 1.0);
    editor.settle();
    let by = Vec2::new(40.0, 30.0);
    let from = editor.rect_of(&middle).left_top() - Vec2::new(30.0, 30.0);
    let went = finger_drags(&mut editor, from, by, shapes[1].id);
    assert!(went.x > 20.0 && went.y > 15.0, "the canvas moves: {went:?}");
    assert_eq!(entities(&editor), shapes);

    // Above the selection's bar, which lies across the middle.
    let from = editor.rect_of(&middle).center() - Vec2::new(0.0, 30.0);
    finger_drags(&mut editor, from, by, shapes[1].id);
    let moved = entities(&editor);
    for (moved, shape) in moved.iter().zip(&shapes) {
        assert_ne!(
            moved.transform(),
            shape.transform(),
            "from on one, all move"
        );
    }
}
