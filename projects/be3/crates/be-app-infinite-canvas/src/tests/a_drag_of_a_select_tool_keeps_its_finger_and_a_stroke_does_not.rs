use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};

#[test]
fn a_drag_of_a_select_tool_keeps_its_finger_and_a_stroke_does_not() {
    let rectangle = card();
    let mut editor = vector_phone(std::slice::from_ref(&rectangle));
    let shape = editor.rect_of(&format!("infinite-canvas.entity.{}", rectangle.id));
    let by = Vec2::new(40.0, 40.0);
    let beside = shape.left_top() - by;
    for (tool, from, keeps) in [
        ("Select", shape.center(), true),
        ("Select", beside, true),
        ("Pen", beside, false),
        ("Rectangle", beside, false),
    ] {
        editor.tap(format!("infinite-canvas.dock.tool.{tool}"));
        editor.fingers(TouchPhase::Start, &[(1, from)]);
        assert!(
            !editor.window().keeps_finger,
            "one that has yet to move drags nothing"
        );
        editor.fingers(TouchPhase::Move, &[(1, from + by)]);
        assert_eq!(editor.window().keeps_finger, keeps, "{tool} from {from:?}");
        editor.fingers(TouchPhase::Cancel, &[(1, from + by)]);
        assert!(!editor.window().keeps_finger, "let go of");
    }
}
