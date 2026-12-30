use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn the_palette_and_the_shortcuts_run_the_canvas_actions() {
    let rectangle = card();
    let mut editor = editor(std::slice::from_ref(&rectangle));
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };

    editor.click(format!("infinite-canvas.entity.{}", rectangle.id));
    editor.key(
        Key::P,
        Modifiers {
            shift: true,
            ..ctrl
        },
    );
    editor.type_text("duplicate");
    editor.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        entities(&editor).len(),
        2,
        "the palette duplicates the selection"
    );

    editor.key(Key::A, ctrl);
    editor.key(Key::G, ctrl);
    let entities = entities(&editor);
    let [group, held @ ..] = &entities[..] else {
        panic!("a group holds them");
    };
    assert!(group.is_group() && held.len() == 2);
    let holds = |entity: &CanvasEntity| entity.holder() == Some(group.id);
    assert!(
        held.iter().all(holds),
        "Ctrl+A then Ctrl+G groups everything"
    );
}
