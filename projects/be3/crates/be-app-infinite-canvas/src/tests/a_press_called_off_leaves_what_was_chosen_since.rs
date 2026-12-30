use super::*;
use be_sdk_beui::beui::{Key, Modifiers, TouchPhase};

/// While a finger holds a shape it selected, the keyboard selects everything: the finger called
/// off takes back only what it chose itself, which is no longer what is chosen.
#[test]
fn a_press_called_off_leaves_what_was_chosen_since() {
    let mut away = card();
    away.id = Uuid::from_u128(2);
    away.shift(CanvasPoint::new(0.0, 200.0));
    let mut editor = vector_phone(&[card(), away]);
    let shape = editor.rect_of(&format!("infinite-canvas.entity.{}", card().id));
    let at = shape.center();
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    editor.key(Key::A, Modifiers::CTRL);
    editor.fingers(TouchPhase::Cancel, &[(1, at)]);
    editor.click("infinite-canvas.delete");
    assert_eq!(entities(&editor), vec![], "both are still selected");
}
