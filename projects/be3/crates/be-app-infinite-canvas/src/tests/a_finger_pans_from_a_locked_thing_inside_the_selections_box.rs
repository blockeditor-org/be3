use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_finger_pans_from_a_locked_thing_inside_the_selections_box() {
    let mut fixed = slab(2, CanvasPoint::default());
    fixed.locked = true;
    let shapes = [
        slab(1, CanvasPoint::new(0.0, -110.0)),
        fixed,
        slab(3, CanvasPoint::new(0.0, 110.0)),
    ];
    let mut editor = vector_phone(&shapes);
    editor.tap(format!("infinite-canvas.entity.{}", shapes[2].id));
    editor.key(Key::A, Modifiers::CTRL);
    editor.settle();
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    let from = editor
        .rect_of(&format!("infinite-canvas.entity.{}", shapes[1].id))
        .center();
    let went = finger_drags(&mut editor, from, Vec2::new(40.0, 30.0), shapes[1].id);
    assert!(went.x > 20.0 && went.y > 15.0, "the canvas moves: {went:?}");
    assert_eq!(entities(&editor), shapes, "and nothing on it");

    // Between them, where nothing is, it is what is selected that moves.
    let from = from + Vec2::new(0.0, 55.0) + went;
    finger_drags(&mut editor, from, Vec2::new(40.0, 30.0), shapes[1].id);
    let moved = entities(&editor);
    assert_ne!(moved[0].transform(), shapes[0].transform());
    assert_ne!(moved[2].transform(), shapes[2].transform());
    assert_eq!(moved[1], shapes[1]);
}
