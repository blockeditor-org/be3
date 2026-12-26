use super::*;

#[test]
fn a_pen_selects_in_a_canvas_that_is_only_read() {
    let shape = card();
    let mut editor = editor(std::slice::from_ref(&shape));
    editor.host().set_editable(false);
    editor.run();
    let at = editor
        .rect_of(&format!("infinite-canvas.entity.{}", shape.id))
        .center();
    editor.pen(PenPhase::Down(PointerButton::Primary), at, 0.5);
    editor.pen(PenPhase::Up(PointerButton::Primary), at, 0.0);
    assert!(
        editor.shown("infinite-canvas.selection-bar"),
        "the pen selects what it taps"
    );
    assert_eq!(entities(&editor), [shape], "and draws nothing");
}
