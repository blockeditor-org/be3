use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

/// Also with the keyboard on a button, which Space let go of does not press then.
#[test]
fn a_drag_with_space_held_pans_wherever_the_keyboard_is() {
    let shape = slab(1, CanvasPoint::default());
    let mut editor = vector_editor(std::slice::from_ref(&shape));
    let test_id = format!("infinite-canvas.entity.{}", shape.id);
    let by = Vec2::new(40.0, 30.0);
    let pan = |editor: &mut BeuiTest<CanvasRoot>| {
        let was = editor.rect_of(&test_id).min;
        let from = was - Vec2::new(40.0, 40.0);
        editor.key_down(Key::Space);
        editor.drag(from, from + by);
        editor.key_up(Key::Space);
        editor.settle();
        editor.rect_of(&test_id).min - was
    };
    assert_eq!(pan(&mut editor), by);

    editor.click(&test_id);
    let duplicate = "infinite-canvas.selection-bar.duplicate";
    let on_duplicate = |editor: &BeuiTest<CanvasRoot>| {
        let document = editor.document();
        let focused = document.focus_ancestry();
        let ids = focused
            .iter()
            .flat_map(|node| document.node_test_ids(*node));
        ids.into_iter().any(|id| *id == *duplicate)
    };
    for _ in 0..20 {
        if on_duplicate(&editor) {
            break;
        }
        editor.key(Key::Tab, Modifiers::NONE);
    }
    assert!(on_duplicate(&editor));
    assert_eq!(pan(&mut editor), by);
    assert_eq!(entities(&editor).len(), 1, "the button isn't pressed");

    assert!(on_duplicate(&editor));
    editor.key_down(Key::Space);
    editor.key_up(Key::Space);
    editor.settle();
    assert_eq!(entities(&editor).len(), 2, "as it is with no drag");
}
