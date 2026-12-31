use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};
use std::time::Duration;

/// On a thing, on a handle and on the empty canvas alike, and with no menu anywhere.
#[test]
fn a_finger_held_still_drags_a_box_from_there() {
    let shapes = [
        slab(1, CanvasPoint::new(0.0, -100.0)),
        slab(2, CanvasPoint::new(0.0, 0.0)),
        slab(3, CanvasPoint::new(0.0, 100.0)),
    ];
    let mut editor = vector_phone(&shapes);
    let shows = |editor: &BeuiTest<CanvasRoot>, id: u128| {
        editor.rect_of(&format!("infinite-canvas.entity.{}", Uuid::from_u128(id)))
    };
    let hold = |editor: &mut BeuiTest<CanvasRoot>, at: Pos2| {
        editor.fingers(TouchPhase::Start, &[(1, at)]);
        editor.advance(Duration::from_secs(1));
        editor.run();
    };
    let lift = |editor: &mut BeuiTest<CanvasRoot>, at: Pos2| {
        editor.fingers(TouchPhase::End, &[(1, at)]);
        editor.settle();
    };
    let view = shows(&editor, 1);
    editor.tap(format!("infinite-canvas.entity.{}", shapes[0].id));

    let on = shows(&editor, 2).center();
    hold(&mut editor, on);
    editor.snapshot("a_held_finger_shows_that_a_box_begins_there");
    lift(&mut editor, on);
    assert!(
        !editor.shown("infinite-canvas.menu.canvas.delete"),
        "no menu"
    );
    editor.tap("infinite-canvas.selection-bar.delete");
    assert_eq!(
        entities(&editor),
        shapes[1..],
        "what was selected still was"
    );

    // From on the second, around the third alone.
    let from = shows(&editor, 2).left_bottom() - Vec2::new(-4.0, 6.0);
    let to = shows(&editor, 3).right_bottom() + Vec2::new(20.0, 20.0);
    let from = from - Vec2::new(0.0, 4.0);
    hold(&mut editor, from);
    editor.fingers(TouchPhase::Move, &[(1, from + (to - from) * 0.5)]);
    editor.fingers(TouchPhase::Move, &[(1, to)]);
    editor.snapshot("a_box_dragged_from_a_held_finger");
    lift(&mut editor, to);
    assert_eq!(entities(&editor), shapes[1..], "nothing moved");
    assert_eq!(shows(&editor, 3).min.x, view.min.x, "nor the canvas");
    assert!(
        !editor.shown("infinite-canvas.selection-bar.delete"),
        "it began inside its side"
    );

    let from = shows(&editor, 2).left_top() - Vec2::new(30.0, 20.0);
    hold(&mut editor, from);
    editor.fingers(TouchPhase::Move, &[(1, from + (to - from) * 0.5)]);
    editor.fingers(TouchPhase::Move, &[(1, to)]);
    lift(&mut editor, to);
    editor.tap("infinite-canvas.selection-bar.delete");
    assert_eq!(entities(&editor), []);
}
