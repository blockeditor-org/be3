use super::*;
use be_sdk_beui::beui::{PenPhase, PointerButton, Vec2};

#[test]
fn a_mouse_or_a_pen_with_the_cursor_moves_a_thing_and_boxes_the_empty_canvas() {
    for pen in [false, true] {
        let shape = slab(1, CanvasPoint::default());
        let mut editor = vector_phone(std::slice::from_ref(&shape));
        let id = format!("infinite-canvas.entity.{}", shape.id);
        let drag = |editor: &mut BeuiTest<CanvasRoot>, from: Pos2, to: Pos2| {
            let between = from + (to - from) * 0.5;
            if pen {
                editor.pen(PenPhase::Down(PointerButton::Primary), from, 0.5);
                editor.pen(PenPhase::Move, between, 0.5);
                editor.pen(PenPhase::Move, to, 0.5);
                editor.pen(PenPhase::Up(PointerButton::Primary), to, 0.0);
            } else {
                editor.drag_along(&[from, between, to]);
            }
            editor.settle();
        };
        // A pen that has yet to be used writes until a tool is chosen.
        editor.tap("infinite-canvas.dock.tool.Cursor");
        let place = editor.rect_of(&id);
        let out = Vec2::new(30.0, 30.0);
        drag(&mut editor, place.min - out, place.max + out);
        assert_eq!(editor.rect_of(&id), place, "the canvas stays");
        assert!(
            editor.shown("infinite-canvas.selection-bar.delete"),
            "boxed"
        );
        drag(&mut editor, place.center(), place.center() + out);
        assert_eq!(editor.rect_of(&id).min, place.min + out, "moved");
    }
}
