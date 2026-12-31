use super::*;
use be_sdk_beui::beui::{TOUCH_DRAG_THRESHOLD, TouchPhase, Vec2};

/// A tap selects, a drag of something selects and moves it, and one of the empty canvas or of a
/// locked thing moves the canvas, whatever is selected.
#[test]
fn a_finger_with_the_cursor_moves_what_can_be_moved_and_else_the_canvas() {
    let mut fixed = slab(2, CanvasPoint::new(0.0, -110.0));
    fixed.locked = true;
    let shapes = [slab(1, CanvasPoint::default()), fixed];
    let mut editor = vector_phone(&shapes);
    let shows = |editor: &BeuiTest<CanvasRoot>, id: u128| {
        editor.rect_of(&format!("infinite-canvas.entity.{}", Uuid::from_u128(id)))
    };
    let near = |shown: Pos2, expected: Pos2| (shown - expected).length() < 1.0;
    let selected = |editor: &BeuiTest<CanvasRoot>| {
        let id = "infinite-canvas.selection-bar.duplicate";
        editor.shown(id)
    };
    let by = Vec2::new(40.0, 30.0);
    // What a finger moves before it drags is not made up for.
    let panned = by * (1.0 - TOUCH_DRAG_THRESHOLD / by.length());
    let drag = |editor: &mut BeuiTest<CanvasRoot>, from: Pos2| {
        editor.fingers(TouchPhase::Start, &[(1, from)]);
        editor.fingers(TouchPhase::Move, &[(1, from + by * 0.5)]);
        editor.fingers(TouchPhase::Move, &[(1, from + by)]);
        // It rests there, so the canvas does not run on.
        editor.advance(std::time::Duration::from_millis(300));
        editor.run();
        editor.fingers(TouchPhase::End, &[(1, from + by)]);
        editor.settle();
    };
    let (one, two) = (shows(&editor, 1), shows(&editor, 2));

    let empty = one.left_top() - Vec2::new(40.0, 40.0);
    drag(&mut editor, empty);
    assert!(
        near(shows(&editor, 1).min, one.min + panned),
        "the canvas follows"
    );
    assert_eq!(entities(&editor), shapes, "and nothing on it moves");
    assert!(!selected(&editor));

    drag(&mut editor, two.center() + panned);
    assert!(
        near(shows(&editor, 2).min, two.min + panned * 2.0),
        "by a locked thing too"
    );
    assert_eq!(entities(&editor), shapes);
    assert!(!selected(&editor), "which it leaves unselected");

    drag(&mut editor, one.center() + panned * 2.0);
    assert!(
        near(shows(&editor, 1).min, one.min + panned * 2.0 + by),
        "it is carried"
    );
    assert!(near(shows(&editor, 2).min, two.min + panned * 2.0), "alone");
    assert!(selected(&editor), "and selected");

    drag(&mut editor, empty + panned * 2.0);
    assert!(selected(&editor), "the canvas moved under what is selected");
    let empty = empty + panned * 3.0;
    editor.fingers(TouchPhase::Start, &[(1, empty)]);
    editor.fingers(TouchPhase::End, &[(1, empty)]);
    editor.settle();
    assert!(!selected(&editor), "a tap beside it lets go of it");
}
