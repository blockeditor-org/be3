use super::*;
use be_sdk_beui::beui::{Key, Modifiers, Pos2, TouchPhase};

const MOVE: Vec2 = Vec2::new(90.0, 40.0);

fn stroke(editor: &mut BeuiTest<CanvasRoot>, from: Pos2) {
    editor.pen(PenPhase::Down(PointerButton::Primary), from, 0.5);
    editor.pen(PenPhase::Move, from + MOVE, 0.7);
    editor.pen(PenPhase::Up(PointerButton::Primary), from + MOVE, 0.0);
    editor.run();
}

fn shapes(editor: &BeuiTest<CanvasRoot>) -> Vec<CanvasShape> {
    entities(editor).iter().map(|entity| entity.shape).collect()
}

#[test]
fn a_pen_draws_until_a_tool_is_chosen() {
    for (profile, drawn) in [
        (CanvasProfile::Prototyping, CanvasShape::Freehand),
        (CanvasProfile::Raster, CanvasShape::Raster),
    ] {
        let mut canvas = Canvas::default();
        canvas.profile = profile;
        let mut editor = open(&canvas, false, &[]);
        // Puts down the pencil an empty raster one opens with.
        editor.key(Key::Escape, Modifiers::NONE);
        let middle = editor.rect_of("infinite-canvas.canvas").center();
        let above = middle - Vec2::new(0.0, 120.0);
        editor.hover(above);
        assert!(
            !editor.window().every_sample,
            "a mouse moving over the canvas has the host merge its moves"
        );
        editor.pen(PenPhase::Move, middle, 0.0);
        assert!(
            editor.window().every_sample,
            "a first stroke loses none of its samples"
        );

        editor.fingers(TouchPhase::Start, &[(1, above)]);
        editor.fingers(TouchPhase::Move, &[(1, above + MOVE)]);
        editor.fingers(TouchPhase::End, &[(1, above + MOVE)]);
        editor.drag(above, above + MOVE);
        editor.run();
        assert_eq!(shapes(&editor), [], "a finger and a mouse select");
        stroke(&mut editor, middle);
        assert_eq!(shapes(&editor), [drawn]);
        assert!(
            pressed(&editor, "infinite-canvas.dock.tool.Cursor"),
            "drawing with a pen chooses no tool"
        );

        editor.click("infinite-canvas.dock.tool.Cursor");
        assert!(!editor.window().every_sample);
        let before = entities(&editor);
        stroke(&mut editor, middle - Vec2::new(200.0, 100.0));
        assert_eq!(
            entities(&editor),
            before,
            "a chosen Select has a pen select"
        );
    }
}
