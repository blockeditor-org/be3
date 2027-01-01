use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};

#[test]
fn a_press_called_off_leaves_what_was_selected() {
    let mut away = card();
    away.id = Uuid::from_u128(2);
    away.shift(CanvasPoint::new(0.0, 200.0));
    let shapes = [card(), away];
    let [first, second] = &shapes;
    let mut editor = vector_phone(&shapes);
    let at = |editor: &BeuiTest<CanvasRoot>, shape: &CanvasEntity| {
        let shape = editor.rect_of(&format!("infinite-canvas.entity.{}", shape.id));
        shape.center()
    };
    let call_off = |editor: &mut BeuiTest<CanvasRoot>, from| {
        editor.fingers(TouchPhase::Start, &[(1, from)]);
        editor.fingers(TouchPhase::Start, &[(2, from + Vec2::new(0.0, 90.0))]);
        editor.fingers(TouchPhase::End, &[(1, from)]);
        editor.fingers(TouchPhase::End, &[(2, from + Vec2::new(0.0, 90.0))]);
    };
    let (one, other) = (at(&editor, first), at(&editor, second));

    call_off(&mut editor, one);
    assert!(
        !editor.shown("infinite-canvas.selection-bar.delete"),
        "nothing was selected, and nothing is"
    );

    editor.fingers(TouchPhase::Start, &[(1, one)]);
    editor.fingers(TouchPhase::End, &[(1, one)]);
    call_off(&mut editor, other);
    editor.click("infinite-canvas.selection-bar.delete");
    assert_eq!(
        entities(&editor),
        vec![second.clone()],
        "the one selected before is the one deleted"
    );
}
