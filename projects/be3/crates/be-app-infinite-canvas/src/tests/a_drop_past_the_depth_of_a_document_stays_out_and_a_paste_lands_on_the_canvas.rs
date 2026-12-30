use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Input, Key, Modifiers};

#[test]
fn a_drop_past_the_depth_of_a_document_stays_out_and_a_paste_lands_on_the_canvas() {
    let center = CanvasPoint::new(-60.0, 0.0);
    let mut frames: Vec<CanvasEntity> = (0..30)
        .map(|index| frame(100 + index, center, CanvasPoint::new(200.0, 200.0)))
        .collect();
    for index in 1..frames.len() {
        let holder = frames[index - 1].id;
        frames[index].name_holder(holder);
    }
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[&frames[..], std::slice::from_ref(&mark)].concat());
    assert_eq!(entities(&editor).len(), 31);
    editor.settle();
    let at = on_screen(&editor, &mark);
    let refused = ["This can't be put there: things can hold one another only 30 deep."];

    editor.drag(at(160.0, 0.0), at(-60.0, 0.0));
    let dropped = entities(&editor);
    let moved = dropped.iter().find(|held| held.id == mark.id).unwrap();
    assert_eq!(
        moved.transform().center,
        center,
        "it goes where it was dropped"
    );
    assert_eq!(moved.holder(), None);
    assert_eq!(editor.take_reported_failures(), refused);

    editor.key(Key::C, Modifiers::CTRL);
    let items = editor.take_copied(formats::CANVAS_ITEMS).remove(0);
    editor.key(Key::Escape, Modifiers::NONE);
    editor.step(vec![Input::Paste(items)]);
    editor.run();
    let pasted = entities(&editor);
    assert_eq!(pasted.len(), 32);
    assert_eq!(pasted.last().unwrap().holder(), None);
    assert_eq!(editor.take_reported_failures(), refused);
}
