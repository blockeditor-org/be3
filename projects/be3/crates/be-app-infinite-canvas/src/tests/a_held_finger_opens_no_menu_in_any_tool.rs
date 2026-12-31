use super::*;
use be_sdk_beui::beui::TouchPhase;

#[test]
fn a_held_finger_opens_no_menu_in_any_tool() {
    for tool in [
        "Cursor",
        "Box",
        "Lasso",
        "Pen",
        "Rectangle",
        "Text",
        "Frame",
        "Eraser",
    ] {
        let mut editor = vector_phone(&[card()]);
        let id = format!("infinite-canvas.entity.{}", card().id);
        let at = editor.rect_of(&id).center();
        editor.tap(format!("infinite-canvas.dock.tool.{tool}"));
        editor.fingers(TouchPhase::Start, &[(1, at)]);
        editor.advance(std::time::Duration::from_secs(1));
        editor.run();
        assert!(!editor.shown("infinite-canvas.menu.canvas.copy"), "{tool}");
        editor.fingers(TouchPhase::End, &[(1, at)]);
        editor.settle();
        assert!(!editor.shown("infinite-canvas.menu.canvas.copy"), "{tool}");
    }
}
