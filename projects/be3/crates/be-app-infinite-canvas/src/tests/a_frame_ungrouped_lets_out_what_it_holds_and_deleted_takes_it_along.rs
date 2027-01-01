use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_frame_ungrouped_lets_out_what_it_holds_and_deleted_takes_it_along() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut inside = slab(2, CanvasPoint::new(0.0, 20.0));
    inside.name_holder(frame.id);
    let mut editor = vector_editor(&[frame.clone(), inside.clone(), mark.clone()]);
    let before = entities(&editor);
    editor.click(on_screen(&editor, &mark)(-160.0, 90.0));

    editor.click("infinite-canvas.arrange.canvas.ungroup");
    let let_out = entities(&editor);
    assert_eq!(let_out.len(), 3);
    assert_eq!(holders(&editor, [inside.id]), [None]);
    assert_eq!(let_out[1].transform(), before[1].transform());
    undo(&mut editor);
    assert_eq!(entities(&editor), before);

    editor.click(on_screen(&editor, &mark)(-160.0, 90.0));
    editor.key(Key::Delete, Modifiers::NONE);
    let left: Vec<Uuid> = entities(&editor).iter().map(|held| held.id).collect();
    assert_eq!(left, [mark.id]);
}
